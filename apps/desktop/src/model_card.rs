//! Model-painted desktop cards (#1611, #1493).
//!
//! A card's default picture comes from the run's archived versioned model. Saved
//! `dui map` runs carry two schema-v1 models: `expanded-model.json` (screen components
//! statically expanded by `dui-expand`, so multi-component and multi-root screens lay
//! out completely) and `source-model.json` (the unexpanded source model). The expanded
//! model is preferred; the source model is the fallback for runs or screens without it. It
//! can be many times larger, so it is read when the first card needs it, see [`SourceFile`].
//! The chosen model is validated with `dui-core` and drawn by the GPUI renderer's card
//! ([`dui_render_gpui::Card`]), the same painter as the map viewer and `draw-models`, with
//! the run directory as its archive folder for images and the page's own fonts.
//! This module reads files only for [`RunModel`] and never consults a captured PNG.
//! `--capture` PNGs stay optional verification evidence in the viewer.
//!
//! Nothing is invented. A screen without a model, or one whose model cannot be laid out,
//! becomes [`CardModel::Unrenderable`] with a reason. What the renderer reports it could not
//! resolve or draw is listed in [`PaintedCard::unverified`].

use crate::i18n::{Strings, UiLang};
use dui_core::{
    action_replay::ReplayEvidence,
    source_model::{Edge, Screen, SourceModel, parts::ModelParts},
};
use dui_render_gpui::viewer::{links::ModelLinks, unproven_size::unproven_sizes};
use dui_render_gpui::{
    Card, RenderEnv, RenderReport, Unfinished, UnfinishedReport, card_env, screen_model_owned,
};
use gpui_kit::WindowTextSystem;
use serde::Deserialize as _;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    io::BufReader,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, OnceLock},
};

/// The unexpanded source model `dui map` writes next to `report.json` and `graph.json`.
pub const DEFAULT_MODEL_FILE: &str = "source-model.json";
/// The additive expanded screen model `dui map` writes beside `source-model.json`.
pub const DEFAULT_EXPANDED_MODEL_FILE: &str = "expanded-model.json";

/// One archived model, validated, kept as the JSON the renderer reads. Each component is
/// kept as compact text and read again only for the card that draws it, so a run of many
/// screens holds little more than its files.
#[derive(Debug)]
pub struct RunDocument {
    /// The document without its components.
    head: Value,
    components: BTreeMap<String, Box<str>>,
    pub screens: Vec<ScreenRef>,
    links: Arc<ModelLinks>,
}

/// A screen of a model: what a desktop screen row is matched against, and its component.
#[derive(Clone, Debug)]
pub struct ScreenRef {
    pub id: String,
    pub name: String,
    pub route: Option<String>,
    pub route_template: Option<String>,
    pub component: String,
    /// The state that the picture shows instead of the default one.
    pub shown_state: Option<String>,
}

impl ScreenRef {
    fn of(screen: &Screen) -> Self {
        Self {
            id: screen.id.clone(),
            name: screen.name.clone(),
            route: screen.route.clone(),
            route_template: screen.route_template.clone(),
            component: screen.component.clone(),
            shown_state: screen.shown_state.as_ref().map(|state| state.name.clone()),
        }
    }
}

impl RunDocument {
    fn read(screens: &[Screen], text: &str) -> Result<Self, String> {
        let parts = ModelParts::read(text)?;
        let components = parts
            .places()
            .map(|(id, place)| (id.to_owned(), text[place].into()))
            .collect();
        let head = Value::Object(parts.into_head());
        Ok(Self::of(screens, head, components))
    }

    /// Leaves out the components that no screen shows. A card is drawn from the component of
    /// its screen only.
    fn keep_screens(&mut self) {
        let shown: BTreeSet<&str> = (self.screens.iter())
            .map(|screen| screen.component.as_str())
            .collect();
        self.components.retain(|id, _| shown.contains(id.as_str()));
    }

    /// Keep the checked screen index and the components from the same document.
    pub(crate) fn from_document(screens: &[Screen], mut head: Value) -> Self {
        let components = match head.get_mut("components").map(Value::take) {
            Some(Value::Array(components)) => components,
            _ => Vec::new(),
        };
        let components: BTreeMap<String, Box<str>> = components
            .into_iter()
            .filter_map(|component| {
                let id = component["id"].as_str()?.to_owned();
                Some((id, component.to_string().into_boxed_str()))
            })
            .collect();
        Self::of(screens, head, components)
    }

    fn of(screens: &[Screen], mut head: Value, components: BTreeMap<String, Box<str>>) -> Self {
        // The document was checked, so its links are readable.
        let edges = head.get_mut("edges").map(Value::take);
        let edges = edges.and_then(|edges| serde_json::from_value::<Vec<Edge>>(edges).ok());
        // A replay is of one screen, which is the only one of its model.
        let replay = (components.len() == 1).then(|| &head["executedDocument"]["replay"]);
        let replay = replay.and_then(|replay| ReplayEvidence::deserialize(replay).ok());
        let links = ModelLinks::new(&edges.unwrap_or_default(), screens);
        let links = links.with_replay(replay.as_ref(), screens);
        head["edges"] = Value::Array(Vec::new());
        let screens = screens.iter().map(ScreenRef::of).collect();
        Self {
            head,
            components,
            screens,
            links: Arc::new(links),
        }
    }

    /// Schema validation requires components to be in strict ID order, the
    /// same order used by the lookup map and the first card in draw-models.
    pub(crate) fn first_component_id(&self) -> Option<&str> {
        self.components.keys().next().map(String::as_str)
    }

    /// The model of one screen: the document with only that screen's component.
    fn screen_model(&self, component: &str) -> Option<Value> {
        let component = serde_json::from_str(self.components.get(component)?).ok()?;
        Some(screen_model_owned(&self.head, component))
    }
}

/// One archived model file of a run.
#[derive(Clone, Debug)]
pub enum ModelLoad {
    Loaded(Arc<RunDocument>),
    /// The run directory has no such archived model.
    Missing,
    /// The archived file exists but is not a valid schema-v1 model.
    Invalid(String),
}

/// Which archived model a card was painted from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelOrigin {
    /// `expanded-model.json`: statically expanded screen components.
    Expanded,
    /// `source-model.json`: the unexpanded source model.
    Source,
}

impl ModelOrigin {
    pub fn label(self) -> &'static str {
        match self {
            ModelOrigin::Expanded => "expanded",
            ModelOrigin::Source => "source",
        }
    }
}

/// The source model of a run. A run whose expanded model has all of its screens never reads
/// it. The clones of one run share what was read.
#[derive(Clone, Debug)]
pub struct SourceFile {
    path: Option<PathBuf>,
    /// The screens of the file, read without the rest of it.
    screens: Arc<OnceLock<Option<Vec<ScreenRef>>>>,
    load: Arc<OnceLock<ModelLoad>>,
}

impl SourceFile {
    fn at(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            screens: Arc::default(),
            load: Arc::default(),
        }
    }

    /// Whether the file lists its screens and has none for this one. This holds no more of the
    /// file than that list.
    pub fn lacks(&self, screen_id: &str, path: &str) -> bool {
        if self.load.get().is_some() {
            return false;
        }
        let screens = self.screens.get_or_init(|| {
            #[derive(serde::Deserialize)]
            struct Listed {
                screens: Vec<Screen>,
            }
            let file = fs::File::open(self.path.as_ref()?).ok()?;
            let listed: Listed = serde_json::from_reader(BufReader::new(file)).ok()?;
            Some(listed.screens.iter().map(ScreenRef::of).collect())
        });
        (screens.as_ref()).is_some_and(|screens| find_screen(screens, screen_id, path).is_none())
    }

    /// What is in the file. The first call reads it.
    pub fn load(&self) -> &ModelLoad {
        self.load.get_or_init(|| {
            let Some(path) = &self.path else {
                return ModelLoad::Missing;
            };
            let mut load = load_model_file(path);
            if let ModelLoad::Loaded(document) = &mut load
                && let Some(document) = Arc::get_mut(document)
            {
                document.keep_screens();
            }
            load
        })
    }
}

/// A model that was read already.
impl From<ModelLoad> for SourceFile {
    fn from(load: ModelLoad) -> Self {
        Self {
            path: None,
            screens: Arc::default(),
            load: Arc::new(OnceLock::from(load)),
        }
    }
}

/// The run-level models, one for all cards of a run. The expanded model is preferred.
#[derive(Clone, Debug)]
pub struct RunModel {
    pub expanded: ModelLoad,
    pub source: SourceFile,
    /// The run directory, which holds the archived images and fonts.
    pub dir: Option<PathBuf>,
}

impl RunModel {
    pub fn missing() -> Self {
        Self {
            expanded: ModelLoad::Missing,
            source: ModelLoad::Missing.into(),
            dir: None,
        }
    }
}

impl RunModel {
    /// The name of the state that a run shows. It is only in the inputs beside the model.
    fn default_state(&self) -> String {
        let inputs = self.dir.as_ref().map(|dir| dir.join("source-inputs.json"));
        let inputs = inputs.and_then(|path| fs::read(path).ok());
        let inputs = inputs.and_then(|text| serde_json::from_slice::<Value>(&text).ok());
        let name = inputs
            .as_ref()
            .and_then(|inputs| inputs["defaultState"].as_str());
        name.unwrap_or("default").to_owned()
    }
}

/// Archive name declared under `key` in `report.json` or `graph.json` when it names a
/// plain file in the run directory, else `default` in the run directory.
fn declared_file(run_dir: &Path, key: &str, default: &str) -> PathBuf {
    for name in ["report.json", "graph.json"] {
        let declared = fs::read_to_string(run_dir.join(name))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|doc| doc.get(key)?.as_str().map(str::to_owned));
        if let Some(file) = declared
            && !file.is_empty()
            && !file.contains(['/', '\\'])
            && file != "."
            && file != ".."
        {
            return run_dir.join(file);
        }
    }
    run_dir.join(default)
}

fn declared_model_file(run_dir: &Path) -> PathBuf {
    declared_file(run_dir, "sourceModel", DEFAULT_MODEL_FILE)
}

/// `expandedModel` from `report.json` / `graph.json`, else `expanded-model.json` next
/// to the source model.
fn declared_expanded_model_file(run_dir: &Path) -> PathBuf {
    declared_file(run_dir, "expandedModel", DEFAULT_EXPANDED_MODEL_FILE)
}

fn load_model_file(path: &Path) -> ModelLoad {
    match fs::read_to_string(path) {
        Ok(text) => read_model(&text),
        Err(_) => ModelLoad::Missing,
    }
}

/// Validate one archived model.
pub(crate) fn read_model(text: &str) -> ModelLoad {
    // The checked model goes before the text is read again: both can be large.
    match SourceModel::from_json(text).map(|model| model.screens) {
        Ok(screens) => match RunDocument::read(&screens, text) {
            Ok(document) => ModelLoad::Loaded(Arc::new(document)),
            Err(reason) => ModelLoad::Invalid(reason),
        },
        Err(errors) => {
            let first = errors
                .first()
                .map(|error| {
                    if error.pointer.is_empty() {
                        error.message.clone()
                    } else {
                        format!("{}: {}", error.pointer, error.message)
                    }
                })
                .unwrap_or_else(|| "validation failed".to_owned());
            ModelLoad::Invalid(first)
        }
    }
}

pub fn load_run_model(run_dir: Option<&Path>) -> RunModel {
    let Some(run_dir) = run_dir else {
        return RunModel::missing();
    };
    RunModel {
        expanded: load_model_file(&declared_expanded_model_file(run_dir)),
        source: SourceFile::at(declared_model_file(run_dir)),
        dir: Some(run_dir.to_owned()),
    }
}

/// The model screen a card is drawn from, and notes on how it was chosen.
#[derive(Debug)]
pub struct ChosenScreen {
    pub document: Arc<RunDocument>,
    pub component: String,
    pub screen: ScreenRef,
    pub origin: ModelOrigin,
    pub notes: Vec<String>,
}

/// A card drawn by the renderer.
pub struct PaintedCard {
    pub card: Rc<Card>,
    pub origin: ModelOrigin,
    /// Where the elements of the card lead, by its model.
    pub links: Arc<ModelLinks>,
    /// The screen of the model, which the run can call something else.
    pub screen: String,
    /// The name of the state that the picture shows.
    pub state: String,
    /// What the renderer could not resolve or draw, and how the model was chosen.
    pub unverified: Vec<String>,
    /// Why the picture may show less or too much.
    pub incomplete: Vec<String>,
    /// The address of the page, when dui made up a value in it.
    pub made_up_address: Option<String>,
    /// That the server has no page at the address and sent this one in its place.
    pub not_found: Option<String>,
}

impl PaintedCard {
    /// What the badge says about the picture.
    pub fn badge(&self, words: &Strings) -> Option<String> {
        let mock = self.made_up_address.is_some();
        let mock = mock.then(|| words.mock_data.to_owned());
        if !self.incomplete.is_empty() {
            // First, because a narrow card cuts the end.
            let parts = [Some(words.may_be_incomplete.to_owned()), mock];
            return Some(parts.into_iter().flatten().collect::<Vec<_>>().join(" · "));
        }
        let gaps = self.unverified.len();
        let gaps = (gaps > 0).then(|| format!("{} · {gaps}", words.unverified));
        let not_found = self.not_found.is_some();
        let not_found = not_found.then(|| words.not_found.to_owned());
        let parts: Vec<_> = mock.into_iter().chain(not_found).chain(gaps).collect();
        (!parts.is_empty()).then(|| parts.join(" · "))
    }
}

/// `dui` lists the address among the mocked values of a model, as the input `execution.url`.
fn made_up_address(model: &Value) -> Option<String> {
    let values = model["mockValues"].as_array()?;
    let address = values
        .iter()
        .find(|value| value["expression"] == "execution.url")?;
    address["value"].as_str().map(str::to_owned)
}

fn not_found(model: &Value) -> Option<String> {
    let notes = model["diagnostics"].as_array()?;
    let note = notes.iter().find(|note| note["code"] == "page-not-found")?;
    note["message"].as_str().map(str::to_owned)
}

#[derive(Clone)]
pub enum CardModel {
    Painted(Rc<PaintedCard>),
    Unrenderable(Unpainted),
}

/// What a card waits for that has no picture yet.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Waiting {
    /// The saved models of its run are being read.
    ForModel,
    /// It is drawn when it is its turn.
    ForTurn,
}

/// Why a screen has no card. It is shown in the viewer's language and reported in English.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unpainted {
    NoModel,
    /// The path the source model has no screen for.
    NoScreen(String),
    NoComponent(ModelOrigin, String),
    InvalidExpanded(String),
    InvalidSource(String),
    LayoutFailed(String),
}

impl fmt::Display for Unpainted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&UiLang::En.unpainted(self))
    }
}

/// The model screen a desktop screen row stands for: same id, or the route the run
/// recorded as its path, or its name where it has no route. No fuzzy matching.
pub fn find_model_screen<'a>(
    model: &'a RunDocument,
    screen_id: &str,
    path: &str,
) -> Option<&'a ScreenRef> {
    find_screen(&model.screens, screen_id, path)
}

fn find_screen<'a>(screens: &'a [ScreenRef], screen_id: &str, path: &str) -> Option<&'a ScreenRef> {
    screens
        .iter()
        .find(|screen| screen.id == screen_id)
        .or_else(|| {
            screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some(path))
        })
        .or_else(|| {
            screens
                .iter()
                .find(|screen| screen.route_template.as_deref() == Some(path))
        })
        .or_else(|| {
            // The row of a screen without a route has the screen's name as its path. A native
            // row can share its path with another one, and its ID tells.
            if screen_id != dui_core::model::Screen::derive_id(path).as_str() {
                return None;
            }
            let mut named =
                (screens.iter()).filter(|screen| screen.route.is_none() && screen.name == path);
            let screen = named.next()?;
            // An old run also has the name for a screen with a route template.
            (named.next().is_none() && screen.route_template.is_none()).then_some(screen)
        })
}

/// Choose the model screen for one screen of a run.
///
/// The expanded model is tried first; when it is absent, invalid or has no matching
/// screen, the source model is used. A screen matched in the expanded model is drawn
/// from it even when that fails, so a failure is reported rather than hidden.
pub fn choose_screen(
    run_model: &RunModel,
    screen_id: &str,
    path: &str,
) -> Result<ChosenScreen, Unpainted> {
    let chosen = |document: &Arc<RunDocument>, screen: &ScreenRef, origin, notes| ChosenScreen {
        document: document.clone(),
        component: screen.component.clone(),
        screen: screen.clone(),
        origin,
        notes,
    };
    if let ModelLoad::Loaded(model) = &run_model.expanded {
        if let Some(screen) = find_model_screen(model, screen_id, path) {
            return Ok(chosen(model, screen, ModelOrigin::Expanded, Vec::new()));
        }
        // A run can have a row that is no screen of either model.
        if run_model.source.lacks(screen_id, path) {
            return Err(Unpainted::NoScreen(path.to_owned()));
        }
    }
    let mut notes = Vec::new();
    if let ModelLoad::Invalid(reason) = &run_model.expanded {
        notes.push(format!(
            "invalid expanded model ({reason}); painted from the source model"
        ));
    }
    let model = match run_model.source.load() {
        ModelLoad::Loaded(model) => model,
        ModelLoad::Missing => {
            return Err(match &run_model.expanded {
                ModelLoad::Missing => Unpainted::NoModel,
                ModelLoad::Invalid(reason) => Unpainted::InvalidExpanded(reason.clone()),
                ModelLoad::Loaded(_) => Unpainted::NoScreen(path.to_owned()),
            });
        }
        ModelLoad::Invalid(reason) => return Err(Unpainted::InvalidSource(reason.clone())),
    };
    let screen = find_model_screen(model, screen_id, path)
        .ok_or_else(|| Unpainted::NoScreen(path.to_owned()))?;
    Ok(chosen(model, screen, ModelOrigin::Source, notes))
}

/// The model of one screen, read and ready to be laid out. Reading it can take long, so it can
/// come from another thread.
pub struct ReadScreen {
    chosen: ChosenScreen,
    model: Value,
    /// The name of the state that the picture shows.
    state: String,
    dir: Option<PathBuf>,
}

/// Reads the model of one screen of a run.
pub fn read_screen(
    run_model: &RunModel,
    screen_id: &str,
    path: &str,
) -> Result<ReadScreen, Unpainted> {
    let chosen = choose_screen(run_model, screen_id, path)?;
    let Some(model) = chosen.document.screen_model(&chosen.component) else {
        return Err(Unpainted::NoComponent(chosen.origin, chosen.component));
    };
    let state = chosen.screen.shown_state.clone();
    Ok(ReadScreen {
        chosen,
        model,
        state: state.unwrap_or_else(|| run_model.default_state()),
        dir: run_model.dir.clone(),
    })
}

/// A card that is being drawn, in steps that a window can take between its frames.
pub struct BegunCard {
    chosen: ChosenScreen,
    state: String,
    incomplete: Vec<String>,
    made_up_address: Option<String>,
    not_found: Option<String>,
    step: Step,
}

enum Step {
    LayOut(Unfinished, Rc<Value>),
    Report(Rc<Card>, UnfinishedReport),
}

impl BegunCard {
    /// Begins the card of a screen at one viewport, with the text system and the device pixels
    /// in a CSS pixel of its window.
    pub fn new(
        read: ReadScreen,
        (width, height): (u32, u32),
        device_scale: f32,
        text: Rc<WindowTextSystem>,
    ) -> Self {
        let model = Rc::new(read.model);
        let env = RenderEnv {
            device_scale,
            ..card_env(&model, width as f32, height as f32, read.dir)
        };
        let incomplete = unproven_sizes(&model, &read.chosen.screen.id).into_iter();
        Self {
            incomplete: incomplete.map(str::to_owned).collect(),
            chosen: read.chosen,
            state: read.state,
            made_up_address: made_up_address(&model),
            not_found: not_found(&model),
            step: Step::LayOut(Unfinished::new(model.clone(), env, None, text), model),
        }
    }

    /// Goes on until the card is drawn or, after a step, it is `late`. The card is the same one,
    /// however often this rested.
    pub fn go_on(&mut self, mut late: impl FnMut() -> bool) -> Option<CardModel> {
        loop {
            match &mut self.step {
                Step::LayOut(layout, model) => {
                    let card = match layout.go_on(&mut late)? {
                        Ok(card) => Rc::new(card),
                        Err(reason) => {
                            return Some(CardModel::Unrenderable(Unpainted::LayoutFailed(reason)));
                        }
                    };
                    let model = Rc::unwrap_or_clone(std::mem::take(model));
                    self.step = Step::Report(card.clone(), UnfinishedReport::new(card, model));
                }
                Step::Report(card, report) => {
                    let report = report.go_on(&mut late)?;
                    let card = card.clone();
                    return Some(CardModel::Painted(Rc::new(self.painted(card, &report))));
                }
            }
        }
    }

    fn painted(&self, card: Rc<Card>, report: &RenderReport) -> PaintedCard {
        let issues = report.unresolved.iter().chain(&report.unrenderable);
        let issues = issues.map(|issue| format!("{}: {}", issue.property, issue.reason));
        PaintedCard {
            card,
            origin: self.chosen.origin,
            links: self.chosen.document.links.clone(),
            screen: self.chosen.screen.id.clone(),
            state: self.state.clone(),
            unverified: self.chosen.notes.iter().cloned().chain(issues).collect(),
            incomplete: self.incomplete.clone(),
            made_up_address: self.made_up_address.clone(),
            not_found: self.not_found.clone(),
        }
    }
}

/// Draws the card for one screen of a run at once. See [`BegunCard`].
pub fn card_for_screen(
    run_model: &RunModel,
    screen_id: &str,
    path: &str,
    viewport: (u32, u32),
    device_scale: f32,
    text: Rc<WindowTextSystem>,
) -> CardModel {
    let read = match read_screen(run_model, screen_id, path) {
        Ok(read) => read,
        Err(reason) => return CardModel::Unrenderable(reason),
    };
    let mut card = BegunCard::new(read, viewport, device_scale, text);
    loop {
        if let Some(card) = card.go_on(|| false) {
            return card;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn loc() -> Value {
        json!({"file": "src/App.tsx", "line": 1, "column": 1, "start": 0, "end": 1})
    }

    fn decl(property: &str, value: Value) -> Value {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": property, "location": loc()}
        })
    }

    fn px_len(value: f64) -> Value {
        json!({"kind": "length", "value": value, "unit": "px"})
    }

    fn color(hex: &str) -> Value {
        json!({"kind": "color", "value": hex})
    }

    fn keyword(value: &str) -> Value {
        json!({"kind": "keyword", "value": value})
    }

    fn text(id: &str, value: &str) -> Value {
        json!({
            "kind": "text",
            "id": id,
            "parts": [{"kind": "literal", "value": value}],
            "location": loc()
        })
    }

    fn element(id: &str, tag: &str, style: Vec<Value>, children: Vec<Value>) -> Value {
        json!({
            "kind": "element",
            "id": id,
            "tag": tag,
            "style": style,
            "children": children,
            "location": loc()
        })
    }

    fn component(id: &str, root: Value) -> Value {
        json!({"id": id, "name": id, "location": loc(), "root": root})
    }

    fn model_doc(screen_component: &str, components: Vec<Value>) -> Value {
        let mut components = components;
        components.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "0"},
            "files": [{"path": "src/App.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
            "screens": [{
                "id": "screen-home",
                "name": "Home",
                "route": "/",
                "component": screen_component,
                "origin": "syntax",
                "location": loc()
            }],
            "components": components
        })
    }

    fn sample_model(root_children: Vec<Value>) -> Value {
        model_doc(
            "Home",
            vec![component(
                "Home",
                element(
                    "root",
                    "div",
                    vec![
                        decl("background", color("#112233")),
                        decl("color", color("#fafafa")),
                        decl("height", px_len(200.0)),
                        decl("paddingTop", px_len(10.0)),
                        decl("paddingStart", px_len(12.0)),
                    ],
                    root_children,
                ),
            )],
        )
    }

    fn button() -> Value {
        element(
            "cta",
            "div",
            vec![
                decl("width", px_len(120.0)),
                decl("height", px_len(40.0)),
                decl("borderWidth", px_len(2.0)),
                decl("borderStyle", keyword("solid")),
                decl("borderColor", color("#ff0000")),
                decl("borderRadius", px_len(8.0)),
            ],
            vec![text("cta-label", "Continue")],
        )
    }

    fn model(doc: &Value) -> Arc<RunDocument> {
        let text = doc.to_string();
        let model = SourceModel::from_json(&text).expect("valid model");
        Arc::new(RunDocument::read(&model.screens, &text).expect("valid model"))
    }

    fn run(expanded: ModelLoad, source: ModelLoad) -> RunModel {
        RunModel {
            expanded,
            source: source.into(),
            dir: None,
        }
    }

    fn chosen(run: &RunModel, id: &str, path: &str) -> ChosenScreen {
        choose_screen(run, id, path).unwrap_or_else(|reason| panic!("unrenderable: {reason}"))
    }

    /// The literal texts of the screen model a card is drawn from, in document order.
    fn texts(chosen: &ChosenScreen) -> Vec<String> {
        fn walk(node: &Value, out: &mut Vec<String>) {
            if node["kind"] == "text" {
                for part in node["parts"].as_array().into_iter().flatten() {
                    if let Some(value) = part["value"].as_str() {
                        out.push(value.to_owned());
                    }
                }
            }
            for child in node["children"].as_array().into_iter().flatten() {
                walk(child, out);
            }
        }
        let model = chosen
            .document
            .screen_model(&chosen.component)
            .expect("screen component");
        let mut out = Vec::new();
        walk(&model["components"][0]["root"], &mut out);
        out
    }

    fn write_run(dir: &Path, model: &Value) {
        fs::write(
            dir.join("report.json"),
            json!({"sourceModel": DEFAULT_MODEL_FILE}).to_string(),
        )
        .expect("test fixture");
        fs::write(dir.join(DEFAULT_MODEL_FILE), model.to_string()).expect("test fixture");
    }

    /// A screen whose root is a custom component instance (`Home` renders `<Shell/>`),
    /// as in the unexpanded source model, and the same screen statically expanded.
    fn instance_source_model() -> Value {
        model_doc(
            "Home",
            vec![
                component(
                    "Home",
                    json!({"kind": "instance", "id": "shell-inst", "component": "Shell", "location": loc()}),
                ),
                component(
                    "Shell",
                    element("shell", "div", vec![], vec![text("t-src", "From source")]),
                ),
            ],
        )
    }

    fn expanded_model() -> Value {
        model_doc(
            "Home",
            vec![component(
                "Home",
                element(
                    "shell",
                    "div",
                    vec![decl("background", color("#eeeeee"))],
                    vec![
                        element(
                            "nav",
                            "nav",
                            vec![decl("height", px_len(48.0))],
                            vec![text("t-nav", "Expanded nav")],
                        ),
                        element(
                            "card",
                            "section",
                            vec![decl("height", px_len(80.0))],
                            vec![text("t-card", "Expanded card")],
                        ),
                    ],
                ),
            )],
        )
    }

    #[test]
    fn loads_and_validates_archived_source_model() {
        let dir = tempfile::tempdir().expect("test fixture");
        write_run(dir.path(), &sample_model(vec![button()]));
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run.expanded, ModelLoad::Missing));
        assert_eq!(run.dir.as_deref(), Some(dir.path()));
        let ModelLoad::Loaded(model) = run.source.load() else {
            panic!("expected a loaded model");
        };
        assert_eq!(model.screens.len(), 1);
        assert!(find_model_screen(model, "other-id", "/").is_some());
        assert!(find_model_screen(model, "screen-home", "/nope").is_some());
        assert!(find_model_screen(model, "other-id", "/nope").is_none());
    }

    #[test]
    fn expanded_model_is_preferred_over_source_model() {
        let dir = tempfile::tempdir().expect("test fixture");
        write_run(dir.path(), &instance_source_model());
        fs::write(
            dir.path().join(DEFAULT_EXPANDED_MODEL_FILE),
            expanded_model().to_string(),
        )
        .expect("test fixture");
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run.expanded, ModelLoad::Loaded(_)));
        let screen = chosen(&run, "screen-home", "/");
        assert_eq!(screen.origin, ModelOrigin::Expanded);
        assert_eq!(texts(&screen), ["Expanded nav", "Expanded card"]);
        assert!(screen.notes.is_empty(), "{:?}", screen.notes);
        // The source model can be many times larger, and no card needs it.
        assert!(run.source.load.get().is_none());
    }

    #[test]
    fn a_screen_that_is_only_in_the_source_model_reads_it_once_and_keeps_the_screens() {
        let dir = tempfile::tempdir().expect("test fixture");
        write_run(dir.path(), &instance_source_model());
        let mut expanded = expanded_model();
        expanded["screens"][0]["id"] = json!("screen-other");
        expanded["screens"][0]["route"] = json!("/other");
        let expanded_file = dir.path().join(DEFAULT_EXPANDED_MODEL_FILE);
        fs::write(expanded_file, expanded.to_string()).expect("test fixture");
        let run = load_run_model(Some(dir.path()));
        let clone = run.clone();
        assert_eq!(
            chosen(&run, "screen-other", "/other").origin,
            ModelOrigin::Expanded
        );
        // A row without a screen needs the list of screens only.
        let reason = choose_screen(&run, "s", "/nowhere").expect_err("no such screen");
        assert_eq!(reason, Unpainted::NoScreen("/nowhere".to_owned()));
        assert!(run.source.load.get().is_none());

        let screen = chosen(&clone, "screen-home", "/");
        assert_eq!(screen.origin, ModelOrigin::Source);
        let Some(ModelLoad::Loaded(document)) = run.source.load.get() else {
            panic!("the clones of a run share the model");
        };
        assert!(Arc::ptr_eq(document, &screen.document));
        assert_eq!(document.components.keys().collect::<Vec<_>>(), ["Home"]);
        // The card gets the same document as from the whole model.
        let whole = model(&instance_source_model());
        assert_eq!(whole.components.len(), 2);
        assert_eq!(document.screen_model("Home"), whole.screen_model("Home"));
    }

    #[test]
    fn a_screen_without_a_route_is_found_by_its_name_only_when_no_other_has_it() {
        let screen = |id: &str, template: Option<&str>| {
            let mut screen = instance_source_model()["screens"][0].clone();
            screen["id"] = json!(id);
            screen["name"] = json!("App");
            screen.as_object_mut().expect("a screen").remove("route");
            if let Some(template) = template {
                screen["routeTemplate"] = json!(template);
            }
            screen
        };
        let row = dui_core::model::Screen::derive_id("App");
        let find = |id: &str, screens: Vec<Value>| {
            let mut doc = instance_source_model();
            doc["screens"] = json!(screens);
            let run = run(ModelLoad::Missing, ModelLoad::Loaded(model(&doc)));
            choose_screen(&run, id, "App").map(|chosen| chosen.screen.id)
        };
        let app = || screen("src/App.tsx#App", None);
        let none = Err(Unpainted::NoScreen("App".to_owned()));
        assert_eq!(
            find(row.as_str(), vec![app()]),
            Ok("src/App.tsx#App".into())
        );
        // Two screens with one name share one row, so it cannot say which of them it is.
        let other = screen("src/admin/App.tsx#App", None);
        assert_eq!(find(row.as_str(), vec![app(), other]), none);
        let template = || screen("route-template:/a/:id", Some("/a/:id"));
        assert_eq!(find(row.as_str(), vec![template(), app()]), none);
        assert_eq!(find(row.as_str(), vec![template()]), none);
        // The ID of a native row also depends on its declaration.
        assert_eq!(find("another declaration", vec![app()]), none);
    }

    #[test]
    fn declared_expanded_model_name_is_honoured_and_cannot_escape() {
        let dir = tempfile::tempdir().expect("test fixture");
        fs::write(
            dir.path().join("graph.json"),
            json!({"sourceModel": "source-model.json", "expandedModel": "screens.json"})
                .to_string(),
        )
        .expect("test fixture");
        assert_eq!(
            declared_expanded_model_file(dir.path()),
            dir.path().join("screens.json")
        );
        fs::write(
            dir.path().join("report.json"),
            json!({"expandedModel": "../escape.json"}).to_string(),
        )
        .expect("test fixture");
        // report.json is consulted first, but an escaping name is ignored.
        assert_eq!(
            declared_expanded_model_file(dir.path()),
            dir.path().join("screens.json")
        );
        fs::remove_file(dir.path().join("graph.json")).expect("test fixture");
        assert_eq!(
            declared_expanded_model_file(dir.path()),
            dir.path().join(DEFAULT_EXPANDED_MODEL_FILE)
        );
    }

    #[test]
    fn source_model_is_the_fallback_when_no_expanded_model_is_archived() {
        let dir = tempfile::tempdir().expect("test fixture");
        write_run(dir.path(), &sample_model(vec![button()]));
        let run = load_run_model(Some(dir.path()));
        let screen = chosen(&run, "screen-home", "/");
        assert_eq!(screen.origin, ModelOrigin::Source);
        assert_eq!(texts(&screen), ["Continue"]);
    }

    #[test]
    fn source_model_paints_screens_the_expanded_model_does_not_carry() {
        let mut expanded = expanded_model();
        expanded["screens"][0]["id"] = json!("screen-other");
        expanded["screens"][0]["route"] = json!("/other");
        let run = run(
            ModelLoad::Loaded(model(&expanded)),
            ModelLoad::Loaded(model(&sample_model(vec![button()]))),
        );
        assert_eq!(chosen(&run, "screen-home", "/").origin, ModelOrigin::Source);
        let other = chosen(&run, "screen-other", "/other");
        assert_eq!(other.origin, ModelOrigin::Expanded);
    }

    #[test]
    fn invalid_expanded_model_falls_back_with_an_unverified_note() {
        let dir = tempfile::tempdir().expect("test fixture");
        write_run(dir.path(), &sample_model(vec![button()]));
        fs::write(
            dir.path().join(DEFAULT_EXPANDED_MODEL_FILE),
            r#"{"files": []}"#,
        )
        .expect("test fixture");
        let loaded = load_run_model(Some(dir.path()));
        assert!(matches!(loaded.expanded, ModelLoad::Invalid(_)));
        let screen = chosen(&loaded, "screen-home", "/");
        assert_eq!(screen.origin, ModelOrigin::Source);
        assert!(
            screen.notes[0].starts_with("invalid expanded model"),
            "{:?}",
            screen.notes
        );
        // Without a source model, the invalid expanded model is the reason.
        let without_source = run(loaded.expanded, ModelLoad::Missing);
        let reason = choose_screen(&without_source, "s", "/")
            .expect_err("an invalid expanded model must not paint");
        assert!(
            reason.to_string().starts_with("invalid expanded model"),
            "{reason}"
        );
    }

    #[test]
    fn multi_component_screen_paints_from_the_expanded_model_only() {
        // The unexpanded source model's screen root is an instance of another component.
        let source = run(
            ModelLoad::Missing,
            ModelLoad::Loaded(model(&instance_source_model())),
        );
        let screen = chosen(&source, "screen-home", "/");
        assert!(texts(&screen).is_empty(), "{:?}", texts(&screen));
        let both = run(
            ModelLoad::Loaded(model(&expanded_model())),
            ModelLoad::Loaded(model(&instance_source_model())),
        );
        let screen = chosen(&both, "screen-home", "/");
        assert_eq!(texts(&screen), ["Expanded nav", "Expanded card"]);
        // The screen model carries only the chosen component, as a one-screen document.
        let card = screen
            .document
            .screen_model(&screen.component)
            .expect("screen component");
        assert_eq!(card["components"].as_array().map(Vec::len), Some(1));
        assert_eq!(card["screens"], json!([]));
    }

    #[test]
    fn invalid_model_is_reported_not_painted() {
        let dir = tempfile::tempdir().expect("test fixture");
        fs::write(dir.path().join(DEFAULT_MODEL_FILE), r#"{"files": []}"#).expect("test fixture");
        let run = load_run_model(Some(dir.path()));
        assert!(
            matches!(run.source.load(), ModelLoad::Invalid(_)),
            "{run:?}"
        );
        let reason = choose_screen(&run, "s", "/").expect_err("invalid model must not paint");
        assert!(
            reason.to_string().starts_with("invalid source model"),
            "{reason}"
        );
    }

    #[test]
    fn declared_model_name_cannot_escape_run_dir() {
        let dir = tempfile::tempdir().expect("test fixture");
        fs::write(
            dir.path().join("report.json"),
            json!({"sourceModel": "../outside.json"}).to_string(),
        )
        .expect("test fixture");
        assert_eq!(
            declared_model_file(dir.path()),
            dir.path().join(DEFAULT_MODEL_FILE)
        );
    }

    #[test]
    fn missing_model_is_unrenderable_without_png_fallback() {
        let dir = tempfile::tempdir().expect("test fixture");
        // A captured PNG next to the run is verification evidence only.
        fs::write(dir.path().join("screen.png"), b"\x89PNG\r\n\x1a\n").expect("test fixture");
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run.source.load(), ModelLoad::Missing));
        assert!(matches!(run.expanded, ModelLoad::Missing));
        assert_eq!(
            choose_screen(&run, "s", "/").map(|screen| screen.component),
            Err(Unpainted::NoModel)
        );
        let none = load_run_model(None);
        assert!(matches!(none.source.load(), ModelLoad::Missing));
        assert!(matches!(none.expanded, ModelLoad::Missing));
    }

    #[test]
    fn unmatched_screen_is_unrenderable() {
        let run = run(
            ModelLoad::Missing,
            ModelLoad::Loaded(model(&sample_model(vec![]))),
        );
        let reason =
            choose_screen(&run, "x", "/settings").expect_err("no matching screen must not paint");
        assert_eq!(
            reason.to_string(),
            "source model has no screen for /settings"
        );
    }

    /// The card is drawn by the GPUI renderer's card, at the asked viewport, and what it
    /// reports joins the notes on how the model was chosen.
    #[gpui_kit::test]
    fn saved_run_cards_are_laid_out_by_the_renderer_card(cx: &mut gpui_kit::TestAppContext) {
        let dir = tempfile::tempdir().expect("test fixture");
        let mut model = sample_model(vec![button()]);
        model["mockValues"] = json!([{
            "expression": "execution.url",
            "value": "/tag/mock",
            "provenance": "mock: dui made up the value in /tag/mock"
        }]);
        model["diagnostics"] = json!([{
            "code": "page-not-found",
            "message": "The server answered with status 404."
        }]);
        write_run(dir.path(), &model);
        fs::write(
            dir.path().join(DEFAULT_EXPANDED_MODEL_FILE),
            r#"{"files": []}"#,
        )
        .expect("test fixture");
        let run = load_run_model(Some(dir.path()));
        let window = cx.add_empty_window();
        let text = window.update(|window, _| window.text_system().clone());
        let CardModel::Painted(painted) =
            card_for_screen(&run, "screen-home", "/", (390, 844), 2.0, text.clone())
        else {
            panic!("a valid source model must paint");
        };
        assert_eq!(painted.origin, ModelOrigin::Source);
        assert_eq!(painted.card.env.width, 390.0);
        assert_eq!(painted.card.env.height, 844.0);
        assert_eq!(painted.card.env.device_scale, 2.0);
        assert_eq!(painted.card.background, 0x112233ff);
        assert!(
            painted.unverified[0].starts_with("invalid expanded model"),
            "{:?}",
            painted.unverified
        );
        assert_eq!(painted.made_up_address.as_deref(), Some("/tag/mock"));
        let said = painted.not_found.as_deref();
        assert_eq!(said, Some("The server answered with status 404."));
        let gaps = painted.unverified.len();
        assert_eq!(
            painted.badge(crate::i18n::strings(UiLang::En)),
            Some(format!("Mock data · Not found · Unverified · {gaps}"))
        );
        let wide = card_for_screen(&run, "screen-home", "/", (1440, 920), 1.0, text);
        assert!(matches!(wide, CardModel::Painted(card) if card.card.env.width == 1440.0));
    }

    #[gpui_kit::test]
    fn a_card_keeps_why_its_page_may_be_incomplete(cx: &mut gpui_kit::TestAppContext) {
        let window = cx.add_empty_window();
        let text = window.update(|window, _| window.text_system().clone());
        let reasons = |notes: Value| {
            let dir = tempfile::tempdir().expect("test fixture");
            let mut model = sample_model(vec![button()]);
            model["diagnostics"] = notes;
            model["mockValues"] = json!([{"expression": "execution.url", "value": "/tag/mock", "provenance": "mock"}]);
            write_run(dir.path(), &model);
            let run = load_run_model(Some(dir.path()));
            let card = card_for_screen(&run, "screen-home", "/", (390, 844), 1.0, text.clone());
            let CardModel::Painted(painted) = card else {
                panic!("a valid source model must paint");
            };
            let badge = painted.badge(crate::i18n::strings(UiLang::En));
            (painted.incomplete.clone(), badge.unwrap_or_default())
        };
        let note = json!([{"code": "unproven-size", "message": "how wide?"}]);
        let (why, badge) = reasons(note);
        assert_eq!(why, ["how wide?"]);
        assert_eq!(badge, "Page may be incomplete · Mock data");
        let (why, badge) = reasons(json!([]));
        assert!(why.is_empty());
        assert!(!badge.contains("incomplete"), "{badge}");
    }

    /// A glyph of the test font is 0.6 of the font size wide, 8.4px at 14px: 8px in whole
    /// pixels of a 1x screen, and 8.5px in those of a 2x screen.
    #[gpui_kit::test]
    fn a_card_is_laid_out_for_the_pixels_of_its_window(cx: &mut gpui_kit::TestAppContext) {
        let label = element(
            "label",
            "span",
            vec![
                decl("fontSize", px_len(14.0)),
                decl("glyphAdvanceRounding", keyword("device-pixel")),
            ],
            vec![text("words", "Continue")],
        );
        let run = run(
            ModelLoad::Missing,
            ModelLoad::Loaded(model(&sample_model(vec![label]))),
        );
        let window = cx.add_empty_window();
        let mut width = |scale: f32| {
            window.simulate_scale_factor_change(scale);
            let card = window.update(|window, _| {
                let (scale, text) = (window.scale_factor(), window.text_system().clone());
                card_for_screen(&run, "screen-home", "/", (390, 844), scale, text)
            });
            let CardModel::Painted(painted) = card else {
                panic!("a valid source model must paint");
            };
            let mut open = vec![&painted.card.layout.tree.root];
            let mut widths = Vec::new();
            while let Some(node) = open.pop() {
                widths.extend(node.text_lines.iter().map(|line| line.width));
                open.extend(&node.children);
            }
            widths
        };
        assert_eq!(width(1.0), [64.0]);
        assert_eq!(width(2.0), [68.0]);
    }
}
