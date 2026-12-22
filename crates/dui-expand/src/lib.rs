//! Renderer-independent source-model expansion.
//!
//! The pass mirrors the model semantics of the base viewer: component instances are
//! inlined with their props bound, branches choose one proven arm, lists are unrolled,
//! outlets and render-props are expanded in their lexical scopes, and fragments are
//! flattened. Values that cannot be proven remain explicit placeholder nodes or opaque
//! expressions; the pass never invokes project code and never invents a value.

/// A logical corner shape in a style object names no physical corner without a proven
/// writing mode.
pub(crate) const LOGICAL_CORNER_WRITING_MODE: &str =
    "a logical corner shape names a physical corner only in a proven writing mode";
pub(crate) const NO_NEUTRAL_TYPED_REPRESENTATION: &str =
    "CSS value has no neutral typed representation for this property";

mod cascade;
mod class_expr;
mod controls;
mod document_ancestry;
mod environment;
mod html_content;
pub mod motion;
mod selection;
mod viewport;

pub use cascade::{BuiltCssCascadeReport, BuiltCssUndecidedContainerRule};
use dui_core::source_model as sm;
pub use environment::safe_area_input;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// User and device media features selected for expansion. The default is the Chrome
/// desktop baseline used by the verification oracle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MediaEnvironment {
    /// Output device dimensions in CSS pixels, independent of the layout viewport.
    /// A static viewport alone supplies no evidence about the device.
    pub screen_size: Option<(u32, u32)>,
    pub hover: sm::MediaHover,
    pub pointer: sm::MediaPointer,
    pub prefers_reduced_motion: sm::MediaReducedMotion,
    pub prefers_contrast: sm::MediaContrast,
    pub forced_colors: sm::MediaForcedColors,
    /// Selected media preference, independent of the document's color-scheme.
    pub prefers_color_scheme: Option<sm::ColorScheme>,
}

impl Default for MediaEnvironment {
    fn default() -> Self {
        Self {
            screen_size: None,
            hover: sm::MediaHover::Hover,
            pointer: sm::MediaPointer::Fine,
            prefers_reduced_motion: sm::MediaReducedMotion::NoPreference,
            prefers_contrast: sm::MediaContrast::NoPreference,
            forced_colors: sm::MediaForcedColors::None,
            prefers_color_scheme: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f64,
    pub height: Option<f64>,
    pub initial_font_size: f64,
    /// Document colour scheme proven from source before expansion. Viewport media
    /// evaluation treats its absence as unproven rather than assuming light or dark.
    pub color_scheme: Option<sm::ColorScheme>,
    /// Selectable user/device media state. It defaults to the Chrome desktop baseline.
    pub media: MediaEnvironment,
}

/// Tri-state result of evaluating one media condition against a viewport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MediaQueryMatch {
    DoesNotMatch,
    Unknown,
    Matches,
}

/// Evaluate the media-condition facts extracted by `dui-css`. Unsupported or missing
/// environment input stays unknown; it is never rounded to a match or a non-match.
pub fn media_query_match(
    condition: &sm::BuiltCssMediaCondition,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> MediaQueryMatch {
    match cascade::media_state(condition, viewport, color_scheme).0 {
        cascade::Tri::No => MediaQueryMatch::DoesNotMatch,
        cascade::Tri::Maybe => MediaQueryMatch::Unknown,
        cascade::Tri::Yes => MediaQueryMatch::Matches,
    }
}

/// Canonical CSS spelling used when a model property is projected back to CSS.
///
/// This queries the cascade mapping registry; it does not carry an independent list.
pub fn style_css_property(property: sm::StyleProperty) -> Option<&'static str> {
    cascade::style_css_property(property)
}

/// First model property registered for one CSS property spelling, when the spelling has
/// a single-property cascade mapping. Multi-property spellings are reported by
/// [`model_properties_for_css_property`].
pub fn model_property_for_css_property(css_property: &str) -> Option<sm::StyleProperty> {
    cascade::model_property_for_css_property(css_property)
}

/// Model properties registered for one CSS property spelling.
///
/// The result includes the cascade registry's multi-property decompositions and is
/// empty when the spelling has no direct model mapping.
pub fn model_properties_for_css_property(css_property: &str) -> Vec<sm::StyleProperty> {
    cascade::model_properties_for_css_property(css_property)
}

/// Model properties one CSS spelling feeds through the font-shaping union resolution
/// of CSS Fonts 4 §6–7, for support reporting. The resolution composes the union maps
/// outside the cascade winner registry, so these spellings do not appear in
/// [`model_properties_for_css_property`].
pub fn font_shaping_model_properties_for_css_property(
    css_property: &str,
) -> Vec<sm::StyleProperty> {
    cascade::font_shaping_model_properties_for_css_property(css_property)
}

/// Whether built-CSS expansion consumes one CSS property spelling, either through a
/// direct model mapping or through a registered logical/shorthand decomposition.
pub fn is_handled_css_property(css_property: &str) -> bool {
    cascade::is_handled_css_property(css_property)
}

/// CSS spellings whose declarations compete with `css_property` through the registered
/// logical/physical property mapping, in sorted order.
pub fn logical_competitors_for_css_property(css_property: &str) -> Vec<String> {
    cascade::logical_competitors(css_property)
        .map(|competitors| competitors.iter().cloned().collect())
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StaticMediaState {
    No,
    Unknown,
    Yes,
}

impl StaticMediaState {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::No, Self::No) => Self::No,
            _ => Self::Unknown,
        }
    }
    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Unknown => Self::Unknown,
        }
    }
}

fn static_media_list_parts(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    for (index, byte) in input.bytes().enumerate() {
        if let Some(mark) = quote {
            if byte == mark {
                quote = None;
            }
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

/// Evaluate stylesheet-owner media against the target screen. Unsupported query logic stays
/// unknown; absence of a viewport likewise cannot prove a feature-bearing query.
fn static_media_screen_state(media: Option<&str>, viewport: Option<Viewport>) -> StaticMediaState {
    let Some(media) = media else {
        return StaticMediaState::Yes;
    };
    if media.trim().is_empty() {
        return StaticMediaState::Yes;
    }
    let mut state = StaticMediaState::No;
    for part in static_media_list_parts(media) {
        let mut query = part.trim().to_ascii_lowercase();
        if query.is_empty() {
            state = state.or(StaticMediaState::Unknown);
            continue;
        }
        let mut negate = false;
        if let Some(rest) = query.strip_prefix("not ") {
            negate = true;
            query = rest.trim().to_owned();
        }
        if let Some(rest) = query.strip_prefix("only ") {
            query = rest.trim().to_owned();
        }
        let (medium, features) = if query.starts_with('(') {
            ("all", query.as_str())
        } else {
            match query.split_once(char::is_whitespace) {
                Some((medium, rest)) => (medium, rest.trim()),
                None => (query.as_str(), ""),
            }
        };
        let mut item = if medium == "print"
            || (medium != "screen" && medium != "all" && !medium.starts_with('('))
        {
            StaticMediaState::No
        } else {
            let features = features
                .strip_prefix("and")
                .map(str::trim)
                .unwrap_or(features);
            if features.is_empty() {
                StaticMediaState::Yes
            } else {
                match viewport {
                    Some(viewport) => match media_query_match(
                        &dui_css::cascade::media_condition(features),
                        Some(viewport),
                        None,
                    ) {
                        MediaQueryMatch::DoesNotMatch => StaticMediaState::No,
                        MediaQueryMatch::Unknown => StaticMediaState::Unknown,
                        MediaQueryMatch::Matches => StaticMediaState::Yes,
                    },
                    None => StaticMediaState::Unknown,
                }
            }
        };
        if negate {
            item = item.not();
        }
        state = state.or(item);
        if state == StaticMediaState::Yes {
            break;
        }
    }
    state
}

/// Refine media-query-only static evidence against the expansion viewport. Handler-gated owners
/// stay unknown until execution; execution-derived evidence (which omits the owner-handler fact)
/// is already settled and is not rewritten here.
fn refine_static_font_screen_evidence(
    document: &mut sm::DocumentStyle,
    viewport: Option<Viewport>,
) {
    for face in &mut document.font_faces {
        let Some(evidence) = face.screen_evidence.as_mut() else {
            continue;
        };
        if evidence.status != sm::FontFaceScreenApplicability::Unknown
            || evidence.owner_has_event_handler != Some(false)
        {
            continue;
        }
        match static_media_screen_state(evidence.media.as_deref(), viewport) {
            StaticMediaState::Yes => {
                evidence.status = sm::FontFaceScreenApplicability::Applies;
                evidence.reason = None;
            }
            StaticMediaState::No => {
                evidence.status = sm::FontFaceScreenApplicability::DoesNotApply;
                evidence.reason =
                    Some("the stylesheet media does not apply to the target screen".to_owned());
            }
            StaticMediaState::Unknown => {}
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceAvailability {
    Loaded,
    Failed,
    Unknown,
}

impl ResourceAvailability {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "loaded" => Some(Self::Loaded),
            "failed" => Some(Self::Failed),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Loaded => "loaded",
            Self::Failed => "failed",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct InputEnvironment {
    pub language: Option<String>,
    pub language_source: sm::LanguageSource,
    pub resources: BTreeMap<String, ResourceAvailability>,
    /// Effective Chromium font-size minimums for the expansion environment. The pure
    /// expander never reads the host profile; the shell supplies either the measured
    /// browser default for the host or an explicit state override.
    pub font_minimums: Option<sm::FontSizeMinimums>,
    /// Proven scroll-indicator facts of the expansion environment. Absent means the
    /// scroll-indicator type itself is unknown.
    pub scrollbar: Option<sm::ScrollbarEnvironment>,
    /// The safe-area insets of the screen. Absent means zero, a rectangular screen.
    pub safe_area: Option<sm::SafeAreaInsets>,
}

impl Default for InputEnvironment {
    fn default() -> Self {
        Self {
            language: None,
            language_source: sm::LanguageSource::Unknown,
            resources: BTreeMap::new(),
            font_minimums: None,
            scrollbar: None,
            safe_area: None,
        }
    }
}

/// Select Chromium's measured default font-size minimums for one host platform and
/// browser UI language. The values and their applicability live in the versioned
/// Chromium UA baseline rather than in expansion code. This is only the default
/// resource selection: an explicit state `fontMinimums` input is the profile override
/// and wins over this value.
pub fn chromium_font_size_minimums(
    platform: &str,
    ui_language: Option<&str>,
) -> Option<sm::FontSizeMinimums> {
    let baseline: Value = serde_json::from_str(dui_css::ua::CHROMIUM_UA_BASELINE).ok()?;
    let data = baseline.get("fontSizeMinimums")?;
    let platform_data = data.get("platformDefaults")?.get(platform)?;
    let integer = |object: &Value, key: &str| -> Option<u32> {
        let value = object.get(key)?.as_u64()?;
        u32::try_from(value).ok()
    };
    let mut minimums = sm::FontSizeMinimums {
        hard_px: integer(platform_data, "hardPx")?,
        logical_px: integer(platform_data, "logicalPx")?,
    };
    if let Some(language) = ui_language
        && let Some(primary) = language.split('-').next()
        && let Some(overrides) = data
            .get("uiLanguageLogicalOverridesPx")
            .and_then(Value::as_object)
    {
        for (language_override, logical) in overrides {
            if primary.eq_ignore_ascii_case(language_override)
                && let Some(logical) = logical.as_u64().and_then(|value| u32::try_from(value).ok())
            {
                minimums.logical_px = logical;
            }
        }
    }
    Some(minimums)
}

pub fn valid_bcp47_language_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    if !(2..=8).contains(&primary.len()) || !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return false;
    }
    parts.all(|part| {
        (1..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InputValues {
    pub slots: BTreeMap<String, Value>,
    pub expressions: BTreeMap<String, Value>,
    pub slot_provenance: BTreeMap<String, String>,
    pub expression_provenance: BTreeMap<String, String>,
    /// Effective source-input state selected by the shell. Static evidence that is scoped
    /// to one initial state must not apply when this is absent or different.
    pub state: Option<String>,
    /// JSON static assets keyed by lowercase sha256. The pure expander reads only these
    /// in-memory values; adapters decide how archive or project bytes enter the inputs.
    pub assets: BTreeMap<String, Value>,
    pub environment: InputEnvironment,
    exact_slots: BTreeMap<String, InputExactness>,
    exact_expressions: BTreeMap<String, InputExactness>,
}

/// Tracks which parts of a declared input came from an immutable static JSON asset.
/// Hand-written input objects stay open because reviewers may supply partial fixtures;
/// an asset is the complete file bytes and is therefore a closed object graph.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct InputExactness {
    exact: bool,
    object: BTreeMap<String, InputExactness>,
    array: Vec<InputExactness>,
}

impl InputExactness {
    fn present(&self) -> bool {
        self.exact
            || self.object.values().any(Self::present)
            || self.array.iter().any(Self::present)
    }
}

fn collect_expression_slot_refs(expression: &sm::Expr, out: &mut BTreeSet<String>) {
    match expression {
        sm::Expr::Slot { slot, .. } | sm::Expr::Item { list: slot, .. } => {
            out.insert(slot.clone());
        }
        _ => {}
    }
    if let Ok(value) = serde_json::to_value(expression) {
        collect_serialized_slot_refs(&value, out);
    }
}

fn collect_serialized_slot_refs(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(object) => {
            if object.get("kind").and_then(Value::as_str) == Some("slot")
                && let Some(slot) = object.get("slot").and_then(Value::as_str)
            {
                out.insert(slot.to_owned());
            }
            for child in object.values() {
                collect_serialized_slot_refs(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_serialized_slot_refs(child, out);
            }
        }
        _ => {}
    }
}

fn static_scope(slots: &BTreeMap<String, RuntimeValue>) -> Scope {
    Scope {
        viewport: None,
        contexts: None,
        route_outlet: None,
        slots: slots.clone(),
        unproven_slots: BTreeMap::new(),
        items: BTreeMap::new(),
        bindings: BTreeMap::new(),
        class_slots: BTreeMap::new(),
        expressions: Rc::new(BTreeMap::new()),
        stack: Vec::new(),
        pure_depth: 0,
        pure_parameters: BTreeSet::new(),
        runtime_location: None,
    }
}

fn seed_static_slot(
    expander: &mut Expander,
    model: &sm::SourceModel,
    id: &str,
    slots: &mut BTreeMap<String, RuntimeValue>,
    visiting: &mut BTreeSet<String>,
    depth: usize,
) {
    if slots.contains_key(id) || depth > 4 || !visiting.insert(id.to_owned()) {
        return;
    }
    let Some(slot) = model
        .components
        .iter()
        .flat_map(|component| component.slots.iter())
        .find(|slot| slot.id == id)
    else {
        visiting.remove(id);
        return;
    };
    if let Some(initial) = &slot.initial {
        let mut refs = BTreeSet::new();
        collect_expression_slot_refs(initial, &mut refs);
        for reference in refs {
            if reference != id {
                seed_static_slot(expander, model, &reference, slots, visiting, depth + 1);
            }
        }
        let mut budget = 65_536;
        let scope = static_scope(slots);
        let value = expander.eval_expr(initial, &scope, None, &mut budget);
        if value.known && !matches!(value.value, RuntimeValue::Unknown) {
            slots.insert(id.to_owned(), value.value);
        }
    }
    visiting.remove(id);
}

/// Evaluate one already-lowered, source-proven first-render expression against the JSON
/// static assets referenced by that expression. This helper is intentionally narrow: it
/// performs no I/O, creates no reviewer input, and returns `None` whenever any subvalue is
/// unresolved. It exists so archive preparation can settle bounded pure application data
/// using the same evaluator and limits as expansion rather than duplicating the semantics.
pub fn evaluate_static_expression(
    model: &sm::SourceModel,
    expression: &sm::Expr,
    assets: BTreeMap<String, Value>,
) -> Option<Value> {
    let values = InputValues {
        assets,
        ..InputValues::default()
    };
    let options = ExpandOptions {
        component: "static-expression".to_owned(),
        values,
        viewport: None,
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    };
    let mut expander = Expander::new(model, &options);
    let mut budget = 262_144;
    let mut slots = BTreeMap::new();
    // First-visit proofs may read first-render state (for example the condition that
    // mounts a child). Seed only the transitive slot reads of this expression, depth
    // bounded; a cycle or an opaque initializer simply stays absent.
    let mut refs = BTreeSet::new();
    collect_expression_slot_refs(expression, &mut refs);
    let mut visiting = BTreeSet::new();
    for slot in refs {
        seed_static_slot(&mut expander, model, &slot, &mut slots, &mut visiting, 0);
    }
    let scope = Scope {
        viewport: None,
        contexts: None,
        route_outlet: None,
        slots,
        unproven_slots: BTreeMap::new(),
        items: BTreeMap::new(),
        bindings: BTreeMap::new(),
        class_slots: BTreeMap::new(),
        expressions: Rc::new(BTreeMap::new()),
        stack: Vec::new(),
        pure_depth: 0,
        pure_parameters: BTreeSet::new(),
        runtime_location: None,
    };
    let value = expander.eval_expr(expression, &scope, None, &mut budget);
    value.known.then(|| runtime_json(&value.value))?
}

#[derive(Clone, Debug)]
pub struct ExpandOptions {
    pub component: String,
    pub values: InputValues,
    pub viewport: Option<Viewport>,
    /// Explicit operator override for the document root font size. When present it
    /// wins over the size proven from `documentStyle.root`.
    pub root_font_size: Option<f64>,
    /// Whether the input tree is the settled result of the explicit execution path.
    /// Static expansion remains the pre-runtime document state.
    pub settled_execution: bool,
    /// Layout-proven content-box inline sizes of query containers, keyed by expanded
    /// element id. These are input facts produced by the shell's bounded cascade/layout
    /// fixed point; expansion itself never asks the layout engine for them.
    pub proven_container_inline_sizes: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpandReport {
    pub component: String,
    #[serde(default)]
    pub environment: sm::ExpansionEnvironment,
    pub placeholders: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placeholders_by_reason: BTreeMap<String, u64>,
    pub expanded_instances: u64,
    pub expanded_branches: u64,
    pub expanded_lists: u64,
    pub expanded_outlets: u64,
    pub expanded_invocations: u64,
    pub synthetic_root: bool,
    /// Refinement envelopes removed by the drawability policy. A renderer never sees
    /// a refinement in the expanded artifact, so it cannot paint an unproven value.
    pub refinement_values_removed: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unresolved_declarations_by_reason: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unresolved_style_entries_by_reason: BTreeMap<String, u64>,
    /// Per-instance built-CSS cascade decisions made for this expansion.
    pub built_css_cascade: cascade::BuiltCssCascadeReport,
    #[serde(default, skip_serializing_if = "dui_expand_is_zero")]
    pub document_ancestry_proofs_applied: u64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub document_ancestry_proofs_rejected: BTreeMap<String, u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// Each expanded node with the source node it comes from, in tree order.
    #[serde(skip)]
    pub sources: Vec<(String, String)>,
}

fn dui_expand_is_zero(value: &u64) -> bool {
    *value == 0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExpandedModel {
    pub model: sm::SourceModel,
    pub report: ExpandReport,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExpandError {
    pub message: String,
}

impl std::fmt::Display for ExpandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ExpandError {}

fn error(message: impl Into<String>) -> ExpandError {
    ExpandError {
        message: message.into(),
    }
}

fn hex_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f'))
}

fn input_assets(root: &Map<String, Value>) -> Result<BTreeMap<String, Value>, ExpandError> {
    let mut out = BTreeMap::new();
    let Some(raw) = root.get("assets") else {
        return Ok(out);
    };
    let entries = raw
        .as_object()
        .ok_or_else(|| error("sourceInputs.assets must be an object"))?;
    for (sha256, entry) in entries {
        if !hex_sha256(sha256) {
            return Err(error(format!(
                "sourceInputs.assets key {sha256:?} is not a lowercase sha256 digest"
            )));
        }
        let entry = entry
            .as_object()
            .ok_or_else(|| error(format!("sourceInputs.assets.{sha256} must be an object")))?;
        if entry
            .get("sha256")
            .and_then(Value::as_str)
            .is_some_and(|value| value != sha256)
        {
            return Err(error(format!(
                "sourceInputs.assets.{sha256}.sha256 does not match its key"
            )));
        }
        if entry
            .get("encoding")
            .and_then(Value::as_str)
            .is_some_and(|encoding| encoding != "json")
        {
            return Err(error(format!(
                "sourceInputs.assets.{sha256}.encoding must be json"
            )));
        }
        let Some(value) = entry.get("value") else {
            return Err(error(format!(
                "sourceInputs.assets.{sha256} has no hydrated JSON value"
            )));
        };
        out.insert(sha256.clone(), value.clone());
    }
    Ok(out)
}

fn resolve_asset_refs(
    value: &Value,
    assets: &BTreeMap<String, Value>,
    depth: usize,
) -> Result<(Value, InputExactness), ExpandError> {
    if depth > 64 {
        return Err(error(
            "sourceInputs asset references exceed the depth bound",
        ));
    }
    match value {
        Value::Object(object) => {
            if let Some(reference) = object.get("$asset").and_then(Value::as_str) {
                if object.len() != 1 {
                    return Err(error(
                        "sourceInputs $asset references must not have sibling fields",
                    ));
                }
                let Some(value) = assets.get(reference) else {
                    return Err(error(format!(
                        "sourceInputs references missing static asset {reference}"
                    )));
                };
                let (value, _) = resolve_asset_refs(value, assets, depth + 1)?;
                return Ok((
                    value,
                    InputExactness {
                        exact: true,
                        ..InputExactness::default()
                    },
                ));
            }
            let mut out = Map::new();
            let mut exact_object = BTreeMap::new();
            for (key, value) in object {
                let (value, exactness) = resolve_asset_refs(value, assets, depth + 1)?;
                if exactness.present() {
                    exact_object.insert(key.clone(), exactness);
                }
                out.insert(key.clone(), value);
            }
            Ok((
                Value::Object(out),
                InputExactness {
                    exact: false,
                    object: exact_object,
                    array: Vec::new(),
                },
            ))
        }
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            let mut exact_array = Vec::with_capacity(items.len());
            for item in items {
                let (value, exactness) = resolve_asset_refs(item, assets, depth + 1)?;
                out.push(value);
                exact_array.push(exactness);
            }
            Ok((
                Value::Array(out),
                InputExactness {
                    exact: false,
                    object: BTreeMap::new(),
                    array: exact_array,
                },
            ))
        }
        _ => Ok((value.clone(), InputExactness::default())),
    }
}

type ResolvedAssetMap = (BTreeMap<String, Value>, BTreeMap<String, InputExactness>);

fn resolve_asset_map(
    values: BTreeMap<String, Value>,
    assets: &BTreeMap<String, Value>,
) -> Result<ResolvedAssetMap, ExpandError> {
    let mut resolved = BTreeMap::new();
    let mut exact = BTreeMap::new();
    for (key, value) in values {
        let (value, exactness) = resolve_asset_refs(&value, assets, 0)?;
        if exactness.present() {
            exact.insert(key.clone(), exactness);
        }
        resolved.insert(key, value);
    }
    Ok((resolved, exact))
}

fn layer_environment(
    entry: &Map<String, Value>,
    selected: &str,
    environment: &mut InputEnvironment,
) -> Result<(), ExpandError> {
    let Some(raw) = entry.get("environment") else {
        return Ok(());
    };
    let object = raw.as_object().ok_or_else(|| {
        error(format!(
            "sourceInputs state {selected:?}.environment must be an object"
        ))
    })?;
    for key in object.keys() {
        if !matches!(
            key.as_str(),
            "language" | "resources" | "fontMinimums" | "scrollbar" | "safeArea"
        ) {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment has unknown field {key:?}"
            )));
        }
    }
    if let Some(language) = object.get("language") {
        match language {
            Value::Null => {
                environment.language = None;
                environment.language_source = sm::LanguageSource::State;
            }
            Value::String(tag) if valid_bcp47_language_tag(tag) => {
                environment.language = Some(tag.clone());
                environment.language_source = sm::LanguageSource::State;
            }
            _ => {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.language must be a BCP 47 tag or null"
                )));
            }
        }
    }
    if let Some(raw_minimums) = object.get("fontMinimums") {
        let minimums = raw_minimums.as_object().ok_or_else(|| {
            error(format!(
                "sourceInputs state {selected:?}.environment.fontMinimums must be an object"
            ))
        })?;
        for key in minimums.keys() {
            if key != "hardPx" && key != "logicalPx" {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.fontMinimums has unknown field {key:?}"
                )));
            }
        }
        let integer = |key: &str| -> Result<u32, ExpandError> {
            minimums
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| {
                    error(format!(
                        "sourceInputs state {selected:?}.environment.fontMinimums.{key} must be a non-negative integer"
                    ))
                })
        };
        environment.font_minimums = Some(sm::FontSizeMinimums {
            hard_px: integer("hardPx")?,
            logical_px: integer("logicalPx")?,
        });
    }
    if let Some(raw_scrollbar) = object.get("scrollbar") {
        let scrollbar = raw_scrollbar.as_object().ok_or_else(|| {
            error(format!(
                "sourceInputs state {selected:?}.environment.scrollbar must be an object"
            ))
        })?;
        for key in scrollbar.keys() {
            if key != "type" && key != "autoThickness" && key != "thinThickness" {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.scrollbar has unknown field {key:?}"
                )));
            }
        }
        let Some(kind) = scrollbar.get("type").and_then(Value::as_str) else {
            return Err(error(format!(
                "sourceInputs state {selected:?}.environment.scrollbar.type must be \"classic\" or \"overlay\""
            )));
        };
        let kind = match kind {
            "classic" => sm::ScrollbarType::Classic,
            "overlay" => sm::ScrollbarType::Overlay,
            _ => {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.scrollbar.type must be \"classic\" or \"overlay\""
                )));
            }
        };
        let thickness = |key: &str| -> Result<Option<f64>, ExpandError> {
            scrollbar
                .get(key)
                .map(|value| {
                    value.as_f64().filter(|number| number.is_finite() && *number > 0.0).ok_or_else(|| {
                        error(format!(
                            "sourceInputs state {selected:?}.environment.scrollbar.{key} must be a positive finite number"
                        ))
                    })
                })
                .transpose()
        };
        environment.scrollbar = Some(sm::ScrollbarEnvironment {
            kind,
            auto_thickness: thickness("autoThickness")?,
            thin_thickness: thickness("thinThickness")?,
        });
    }
    if let Some(raw) = object.get("safeArea") {
        environment.safe_area = Some(environment::safe_area_input(raw).map_err(|problem| {
            error(format!(
                "sourceInputs state {selected:?}.environment.safeArea {problem}"
            ))
        })?);
    }
    if let Some(resources) = object.get("resources") {
        let resources = resources.as_object().ok_or_else(|| {
            error(format!(
                "sourceInputs state {selected:?}.environment.resources must be an object"
            ))
        })?;
        for (resource, availability) in resources {
            if resource.is_empty() {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.resources has an empty resource key"
                )));
            }
            let Some(availability) = availability.as_str().and_then(ResourceAvailability::parse)
            else {
                return Err(error(format!(
                    "sourceInputs state {selected:?}.environment.resources.{resource} must be loaded, failed, or unknown"
                )));
            };
            environment.resources.insert(resource.clone(), availability);
        }
    }
    Ok(())
}

/// Read one state from the normalized `sourceInputs` shape used by `dui.json`.
/// The reserved `default` state is the first-visit layer: it is applied underneath the
/// declared default state and is also the expansion state when no project default exists.
/// Other named states remain exact, except additive `mock:` states, which layer over the
/// same default base so they cannot drop structure visible in the default expansion.
/// Without a state name the declared default is used;
/// without a default the first sorted state is used, keeping the operation deterministic.
pub fn input_values(
    source_inputs: &Value,
    state: Option<&str>,
) -> Result<InputValues, ExpandError> {
    let root = source_inputs
        .as_object()
        .ok_or_else(|| error("sourceInputs must be an object"))?;
    let states = root
        .get("states")
        .and_then(Value::as_object)
        .ok_or_else(|| error("sourceInputs.states must be an object"))?;
    if states.is_empty() {
        return Err(error("sourceInputs.states must not be empty"));
    }
    let declared_default = root.get("defaultState").and_then(Value::as_str);
    let selected = match state {
        Some("default") => declared_default.unwrap_or("default").to_owned(),
        Some(state) => state.to_owned(),
        None => declared_default
            .map(str::to_owned)
            .or_else(|| states.keys().next().cloned())
            .ok_or_else(|| error("sourceInputs has no selectable state"))?,
    };
    let entry = states
        .get(&selected)
        .and_then(Value::as_object)
        .ok_or_else(|| error(format!("sourceInputs state {selected:?} does not exist")))?;
    let default_layer = states.get("default").and_then(Value::as_object);
    let use_default_layer =
        declared_default == Some(selected.as_str()) || selected.starts_with("mock:");
    let read = |entry: &Map<String, Value>,
                name: &str,
                out: &mut BTreeMap<String, Value>|
     -> Result<(), ExpandError> {
        if let Some(raw) = entry.get(name) {
            let object = raw.as_object().ok_or_else(|| {
                error(format!(
                    "sourceInputs state {selected:?}.{name} must be an object"
                ))
            })?;
            for (key, value) in object {
                out.insert(key.clone(), value.clone());
            }
        }
        Ok(())
    };
    let read_provenance = |entry: &Map<String, Value>,
                           name: &str,
                           out: &mut BTreeMap<String, String>|
     -> Result<(), ExpandError> {
        if let Some(raw) = entry
            .get("provenance")
            .and_then(Value::as_object)
            .and_then(|p| p.get(name))
        {
            let object = raw.as_object().ok_or_else(|| {
                error(format!(
                    "sourceInputs state {selected:?}.provenance.{name} must be an object"
                ))
            })?;
            for (key, value) in object {
                if let Some(value) = value.as_str() {
                    out.insert(key.clone(), value.to_owned());
                }
            }
        }
        Ok(())
    };
    let mut slots = BTreeMap::new();
    let mut expressions = BTreeMap::new();
    let mut slot_provenance = BTreeMap::new();
    let mut expression_provenance = BTreeMap::new();
    let mut environment = InputEnvironment::default();
    let mock_state = selected.starts_with("mock:");
    let layer = |entry: &Map<String, Value>,
                 slots: &mut BTreeMap<String, Value>,
                 expressions: &mut BTreeMap<String, Value>,
                 slot_provenance: &mut BTreeMap<String, String>,
                 expression_provenance: &mut BTreeMap<String, String>,
                 environment: &mut InputEnvironment|
     -> Result<(), ExpandError> {
        layer_environment(entry, &selected, environment)?;
        read(entry, "slots", slots)?;
        read(entry, "expressions", expressions)?;
        read_provenance(entry, "slots", slot_provenance)?;
        read_provenance(entry, "expressions", expression_provenance)?;
        // A higher layer without explicit provenance still wins. Do not leave a lower
        // layer's mock label attached to a declared or first-visit-proven value.
        for (name, values, provenance) in [
            ("slots", slots as &BTreeMap<String, Value>, slot_provenance),
            (
                "expressions",
                expressions as &BTreeMap<String, Value>,
                expression_provenance,
            ),
        ] {
            let entry_values = entry.get(name).and_then(Value::as_object);
            let entry_provenance = entry
                .get("provenance")
                .and_then(Value::as_object)
                .and_then(|p| p.get(name))
                .and_then(Value::as_object);
            if let Some(entry_values) = entry_values {
                for key in entry_values.keys() {
                    if !entry_provenance.is_some_and(|p| p.contains_key(key))
                        && values.contains_key(key)
                    {
                        provenance.remove(key);
                    }
                }
            }
        }
        Ok(())
    };
    if mock_state {
        // Mock is the lowest layer. It fills runtime inputs that neither the first-visit
        // contract nor the declared project default proves, so mock expansion cannot drop
        // structure shown by those authoritative layers.
        layer(
            entry,
            &mut slots,
            &mut expressions,
            &mut slot_provenance,
            &mut expression_provenance,
            &mut environment,
        )?;
        if use_default_layer && let Some(layer_entry) = default_layer {
            let measured = entry
                .get("slots")
                .and_then(Value::as_object)
                .map(|values| {
                    values
                        .keys()
                        .filter(|key| {
                            entry
                                .get("provenance")
                                .and_then(Value::as_object)
                                .and_then(|p| p.get("slots"))
                                .and_then(Value::as_object)
                                .and_then(|p| p.get(*key))
                                .and_then(Value::as_str)
                                .is_some_and(|text| text.starts_with("measured:"))
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            layer(
                layer_entry,
                &mut slots,
                &mut expressions,
                &mut slot_provenance,
                &mut expression_provenance,
                &mut environment,
            )?;
            // An explicitly selected measured domain is a control choice, not an estimate.
            // It must be able to replace the generated first-render value so reviewers can
            // inspect every finite runtime-measurement state; a project-declared default
            // still wins in the layer below.
            for key in measured {
                if let Some(value) = entry
                    .get("slots")
                    .and_then(Value::as_object)
                    .and_then(|values| values.get(&key))
                {
                    slots.insert(key.clone(), value.clone());
                }
                if let Some(value) = entry
                    .get("provenance")
                    .and_then(Value::as_object)
                    .and_then(|p| p.get("slots"))
                    .and_then(Value::as_object)
                    .and_then(|p| p.get(&key))
                    .and_then(Value::as_str)
                {
                    slot_provenance.insert(key, value.to_owned());
                }
            }
        }
        if declared_default.is_some_and(|name| name != selected && name != "default")
            && let Some(base) = declared_default
                .and_then(|name| states.get(name))
                .and_then(Value::as_object)
        {
            layer(
                base,
                &mut slots,
                &mut expressions,
                &mut slot_provenance,
                &mut expression_provenance,
                &mut environment,
            )?;
        }
    } else {
        if use_default_layer && let Some(layer_entry) = default_layer {
            layer(
                layer_entry,
                &mut slots,
                &mut expressions,
                &mut slot_provenance,
                &mut expression_provenance,
                &mut environment,
            )?;
        }
        layer(
            entry,
            &mut slots,
            &mut expressions,
            &mut slot_provenance,
            &mut expression_provenance,
            &mut environment,
        )?;
    }
    let assets = input_assets(root)?;
    let (slots, exact_slots) = resolve_asset_map(slots, &assets)?;
    let (expressions, exact_expressions) = resolve_asset_map(expressions, &assets)?;
    Ok(InputValues {
        slots,
        expressions,
        slot_provenance,
        expression_provenance,
        state: Some(selected),
        assets,
        environment,
        exact_slots,
        exact_expressions,
    })
}

#[derive(Clone, Debug)]
enum RuntimeValue {
    Unknown,
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<RuntimeValue>),
    /// Arrays and maps created inside a bounded local program. The shared cell is
    /// intentional: it is exactly JavaScript's local object identity, while remaining
    /// confined to one deterministic expansion evaluation.
    LocalArray(Rc<RefCell<Vec<RuntimeValue>>>),
    LocalMap(Rc<RefCell<Vec<(RuntimeValue, RuntimeValue)>>>),
    Object(Rc<RuntimeObject>),
    NodeContent(Rc<NodeContent>),
    FunctionContent(Rc<FunctionContent>),
    PureFunction(Rc<PureFunction>),
}

#[derive(Clone, Debug)]
struct RuntimeObject {
    fields: BTreeMap<String, RuntimeValue>,
    closed: bool,
    /// Own keys proven absent even when the object is open. Object-rest destructuring
    /// produces these negative facts; ordinary objects start with an empty set.
    excluded_keys: BTreeSet<String>,
}

fn runtime_style_css_key(key: &str) -> String {
    key.chars()
        .flat_map(|character| {
            if character.is_ascii_uppercase() {
                vec!['-', character.to_ascii_lowercase()]
            } else {
                vec![character]
            }
        })
        .collect()
}

/// Style-object keys whose numbers the model takes directly, and custom properties, whose
/// numbers stay as written.
fn runtime_number_typed_key(key: &str) -> bool {
    matches!(
        key,
        "width" | "height" | "aspectRatio" | "opacity" | "tabSize"
    ) || key.starts_with("--")
}

/// The declaration text a number in a runtime style object stands for: the bare number when
/// the property grammar takes one (unitless properties and `0`), otherwise a `px` length.
/// `None` when the grammar proves neither, so the value stays unresolved.
fn runtime_number_css(css_property: &str, number: f64) -> Option<String> {
    if !number.is_finite() {
        return None;
    }
    let bare = format!("{number}");
    if matches!(
        dui_css::grammar::validate_value(css_property, &bare),
        dui_css::grammar::GrammarVerdict::Valid
    ) {
        return Some(bare);
    }
    let length = format!("{bare}px");
    match dui_css::grammar::validate_value(css_property, &length) {
        dui_css::grammar::GrammarVerdict::Valid => Some(length),
        dui_css::grammar::GrammarVerdict::Invalid | dui_css::grammar::GrammarVerdict::Unknown => {
            None
        }
    }
}

fn runtime_background_input(
    object: &RuntimeObject,
) -> Option<dui_css::cascade::BackgroundInput<'_>> {
    let mut input = dui_css::cascade::BackgroundInput::default();
    let mut runtime_decides_importance = false;
    for (key, value) in &object.fields {
        let RuntimeValue::String(raw) = value else {
            continue;
        };
        let css_key = runtime_style_css_key(key);
        if !dui_css::cascade::background_input_property(&css_key) {
            continue;
        }
        let raw_value = raw.trim();
        let (_value_without_importance, importance) =
            dui_css::syntax::split_declaration_importance(raw_value);
        if importance == Some(true) {
            runtime_decides_importance = true;
            continue;
        }
        input.push(&css_key, raw_value);
    }
    (input.present() && !runtime_decides_importance).then_some(input)
}

/// The fields of a style object, which are kept sorted by name. `true` when they are in
/// declaration order instead: from the style text of an executed element, or from the source
/// positions of an object literal.
fn declared_fields<'a>(
    object: &'a RuntimeObject,
    inline_css: Option<&str>,
    style: &[sm::StyleDeclaration],
    unresolved: &[sm::UnresolvedStyle],
) -> (Vec<(&'a String, &'a RuntimeValue)>, bool) {
    let mut fields: Vec<_> = object.fields.iter().collect();
    let mut order = BTreeMap::<String, u32>::new();
    if let Some(css) = inline_css {
        for (index, piece) in dui_css::split_declarations(css).iter().enumerate() {
            if let Some((name, _)) = piece.split_once(':')
                && let Some(name) = dui_css::supports::declaration_property_name(name.trim())
            {
                order.insert(name, index as u32);
            }
        }
    } else {
        let records = style
            .iter()
            .filter(|item| item.from.syntax == sm::StyleSyntax::Inline)
            .map(|item| (item.from.text.as_str(), &item.from.location))
            .chain(
                unresolved
                    .iter()
                    .filter(|item| item.syntax == sm::StyleSyntax::Inline)
                    .map(|item| (item.text.as_str(), &item.location)),
            );
        let mut file: Option<&str> = None;
        for (text, location) in records {
            // A spread puts keys between the written ones.
            let Some((name, _)) = text.split_once(':').filter(|_| !text.starts_with("...")) else {
                return (fields, false);
            };
            let name = name.trim().trim_matches(['"', '\'']);
            if file.is_some_and(|file| file != location.file)
                || order
                    .insert(runtime_style_css_key(name), location.start)
                    .is_some_and(|start| start != location.start)
            {
                return (fields, false);
            }
            file = Some(&location.file);
        }
    }
    let position = |key: &str| order.get(&runtime_style_css_key(key)).copied();
    if !object.closed || fields.iter().any(|(key, _)| position(key).is_none()) {
        return (fields, false);
    }
    fields.sort_by_key(|(key, _)| position(key));
    (fields, true)
}

/// The inline declarations of one model value that is composed from several CSS properties.
struct ComposedInline {
    /// The declarations as one CSS declaration list.
    text: String,
    /// Why the list does not tell what is declared.
    unknown: Option<&'static str>,
}

const UNKNOWN_INLINE_INPUT: &str = "a style object value that composes with others is not known";

/// Reads the inline inputs of `property`. `None` when the object has none.
fn composed_inline(
    property: sm::StyleProperty,
    fields: &[(&String, &RuntimeValue)],
    ordered: bool,
    inline_css: Option<&str>,
) -> Option<ComposedInline> {
    let input = |name: &str| dui_css::properties::composition_input(name) == Some(property);
    let mut unknown = None;
    let mut present = false;
    let mut declarations = Vec::new();
    for (key, value) in fields {
        let name = runtime_style_css_key(key);
        if !input(&name) {
            continue;
        }
        let raw = match value {
            RuntimeValue::Undefined | RuntimeValue::Null => continue,
            RuntimeValue::String(raw) => raw.trim().to_owned(),
            // A runtime passes the number through, except where CSS needs a length.
            RuntimeValue::Number(number) if number.is_finite() && name == "border" => {
                format!("{number}px")
            }
            RuntimeValue::Number(number) if number.is_finite() => number.to_string(),
            _ => {
                unknown = Some(UNKNOWN_INLINE_INPUT);
                continue;
            }
        };
        present = true;
        let (value, importance) = dui_css::syntax::split_declaration_importance(&raw);
        if importance == Some(true) {
            // The runtime decides what an `!important` suffix means in a style object.
            unknown = Some(dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON);
        }
        if !dui_css::legacy::invalid_declaration(&name, value) {
            declarations.push((name, raw));
        }
    }
    if !present {
        return None;
    }
    // The style text of an executed element also keeps the order and the importance.
    if let Some(css) = inline_css {
        let text = dui_css::split_declarations(css)
            .iter()
            .filter_map(|piece| {
                let (name, raw) = piece.split_once(':')?;
                let name = dui_css::supports::declaration_property_name(name.trim())?;
                let value = dui_css::syntax::split_declaration_importance(raw.trim()).0;
                (input(&name) && !dui_css::legacy::invalid_declaration(&name, value))
                    .then(|| format!("{name}: {};", raw.trim()))
            })
            .collect::<Vec<_>>();
        if !text.is_empty() {
            return Some(ComposedInline {
                text: text.join(" "),
                unknown: None,
            });
        }
    }
    if unknown.is_none()
        && !ordered
        && declarations.len() > 1
        && declarations.iter().any(|(name, _)| {
            matches!(
                name.as_str(),
                "border" | "border-image" | "-webkit-mask-box-image"
            )
        })
    {
        unknown = Some(dui_css::border_image::UNORDERED_SHORTHAND);
    }
    Some(ComposedInline {
        text: declarations
            .iter()
            .map(|(name, raw)| format!("{name}: {raw};"))
            .collect::<Vec<_>>()
            .join(" "),
        unknown,
    })
}

fn runtime_mask_input(object: &RuntimeObject) -> Option<dui_css::mask::MaskInput<'_>> {
    let mut input = dui_css::mask::MaskInput::default();
    for (key, value) in &object.fields {
        let RuntimeValue::String(raw) = value else {
            continue;
        };
        let css_key = runtime_style_css_key(key);
        if !dui_css::mask::input_property(&css_key) {
            continue;
        }
        let raw_value = raw.trim();
        if dui_css::syntax::split_declaration_importance(raw_value).1 == Some(true) {
            // The runtime decides what an `!important` suffix means in a style object.
            return None;
        }
        input.push(&css_key, raw_value);
    }
    // Object keys are stored sorted, so two mask keys may have been written in either
    // order. Order matters only where two keys give one longhand different values, such
    // as a shorthand that resets a longhand written before it.
    let mut longhands: BTreeMap<&str, String> = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for (key, value) in &object.fields {
        let RuntimeValue::String(raw) = value else {
            continue;
        };
        let css_key = runtime_style_css_key(key);
        let mut own = dui_css::mask::MaskInput::default();
        if !own.push(&css_key, raw.trim()) {
            continue;
        }
        for longhand in dui_css::mask::LONGHANDS {
            let Some(value) = own.declared(longhand) else {
                continue;
            };
            match longhands.get(longhand) {
                Some(earlier) if earlier != value => {
                    conflicts.insert(key.as_str());
                }
                Some(_) => {}
                None => {
                    longhands.insert(longhand, value.to_owned());
                }
            }
        }
    }
    if !conflicts.is_empty() {
        let keys: Vec<String> = object
            .fields
            .keys()
            .map(|key| runtime_style_css_key(key))
            .filter(|key| dui_css::mask::input_property(key))
            .collect();
        input.fail(format!(
            "{}: declaration order in the style object is unknown",
            keys.join(", ")
        ));
    }
    input.present().then_some(input)
}

/// Negative keys in a left-to-right object merge. Only keys excluded by every open
/// spread input remain impossible; an explicit merged field always wins over them.
fn merged_excluded_keys<'a>(
    objects: impl Iterator<Item = &'a Rc<RuntimeObject>>,
    fields: &BTreeMap<String, RuntimeValue>,
    closed: bool,
) -> BTreeSet<String> {
    if closed {
        return BTreeSet::new();
    }
    let open: Vec<_> = objects.filter(|object| !object.closed).collect();
    let Some((first, rest)) = open.split_first() else {
        return BTreeSet::new();
    };
    let mut excluded = first.excluded_keys.clone();
    for object in rest {
        excluded = excluded
            .intersection(&object.excluded_keys)
            .cloned()
            .collect();
    }
    for key in fields.keys() {
        excluded.remove(key);
    }
    excluded
}

fn runtime_element(tag: RuntimeValue, props: RuntimeValue) -> RuntimeValue {
    let mut fields = BTreeMap::new();
    fields.insert("$duiElement".into(), RuntimeValue::Bool(true));
    fields.insert("tag".into(), tag);
    fields.insert("props".into(), props);
    RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    }))
}

fn as_runtime_element(value: &RuntimeValue) -> Option<(&RuntimeValue, &Rc<RuntimeObject>)> {
    let RuntimeValue::Object(object) = value else {
        return None;
    };
    if !matches!(
        object.fields.get("$duiElement"),
        Some(RuntimeValue::Bool(true))
    ) {
        return None;
    }
    let tag = object.fields.get("tag")?;
    let Some(RuntimeValue::Object(props)) = object.fields.get("props") else {
        return None;
    };
    Some((tag, props))
}

fn empty_location() -> sm::Location {
    sm::Location {
        file: String::new(),
        line: 0,
        column: 0,
        start: 0,
        end: 0,
    }
}

fn runtime_location(scope: &Scope) -> sm::Location {
    scope
        .runtime_location
        .clone()
        .unwrap_or_else(empty_location)
}

#[derive(Clone, Debug)]
struct RouteOutlet {
    chain: Vec<String>,
    viewport: Option<Viewport>,
    target_location: sm::Location,
    consumed: Rc<Cell<bool>>,
    skipped_by_branch: Rc<Cell<bool>>,
}

#[derive(Clone, Debug)]
struct NodeContent {
    nodes: Vec<sm::Node>,
    scope: Scope,
    declaration_stack: Vec<String>,
    route_outlet: Option<Rc<RouteOutlet>>,
}

#[derive(Clone, Debug)]
struct FunctionContent {
    parameters: Vec<sm::BindingPattern>,
    nodes: Vec<sm::Node>,
    scope: Scope,
}

#[derive(Clone, Debug)]
struct PureFunction {
    parameters: Vec<sm::BindingPattern>,
    body: sm::Expr,
    scope: Scope,
}

#[derive(Clone, Debug)]
struct Eval {
    known: bool,
    value: RuntimeValue,
}

impl Eval {
    fn known(value: RuntimeValue) -> Self {
        Self { known: true, value }
    }
    fn unknown() -> Self {
        Self {
            known: false,
            value: RuntimeValue::Unknown,
        }
    }
}

#[derive(Clone, Debug)]
struct ProgramBinding {
    value: RuntimeValue,
    mutable: bool,
}

type ProgramEnv = Vec<BTreeMap<String, ProgramBinding>>;

#[derive(Debug)]
enum ProgramFlow {
    Normal,
    Break,
    Continue,
    Return(RuntimeValue),
    Fail,
}

#[derive(Clone, Debug)]
struct Scope {
    viewport: Option<Viewport>,
    contexts: Option<Rc<BTreeMap<String, Eval>>>,
    route_outlet: Option<Rc<RouteOutlet>>,
    slots: BTreeMap<String, RuntimeValue>,
    unproven_slots: BTreeMap<String, String>,
    items: BTreeMap<String, RuntimeValue>,
    bindings: BTreeMap<String, RuntimeValue>,
    class_slots: BTreeMap<String, class_expr::ClassText>,
    expressions: Rc<BTreeMap<String, Value>>,
    stack: Vec<String>,
    pure_depth: usize,
    pure_parameters: BTreeSet<String>,
    runtime_location: Option<sm::Location>,
}

fn json_runtime_with_closed(value: &Value, closed: bool) -> RuntimeValue {
    match value {
        Value::Null => RuntimeValue::Null,
        Value::Bool(value) => RuntimeValue::Bool(*value),
        Value::Number(value) => RuntimeValue::Number(value.as_f64().unwrap_or(f64::NAN)),
        Value::String(value) => RuntimeValue::String(value.clone()),
        Value::Array(items) => RuntimeValue::Array(
            items
                .iter()
                .map(|item| json_runtime_with_closed(item, closed))
                .collect(),
        ),
        Value::Object(fields) => RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: fields
                .iter()
                .map(|(k, v)| (k.clone(), json_runtime_with_closed(v, closed)))
                .collect(),
            closed,
        })),
    }
}

fn json_runtime(value: &Value) -> RuntimeValue {
    json_runtime_with_closed(value, false)
}

fn exact_json_runtime(value: &Value) -> RuntimeValue {
    json_runtime_with_closed(value, true)
}

fn input_json_runtime(
    value: &Value,
    exactness: Option<&InputExactness>,
    inherited_exact: bool,
) -> RuntimeValue {
    let exact = inherited_exact || exactness.is_some_and(|exactness| exactness.exact);
    match value {
        Value::Array(items) => RuntimeValue::Array(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    input_json_runtime(
                        item,
                        exactness.and_then(|exactness| exactness.array.get(index)),
                        exact,
                    )
                })
                .collect(),
        ),
        Value::Object(fields) => RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: fields
                .iter()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        input_json_runtime(
                            value,
                            exactness.and_then(|exactness| exactness.object.get(key)),
                            exact,
                        ),
                    )
                })
                .collect(),
            closed: exact,
        })),
        _ => json_runtime_with_closed(value, false),
    }
}

fn runtime_json(value: &RuntimeValue) -> Option<Value> {
    match value {
        RuntimeValue::Null => Some(Value::Null),
        RuntimeValue::Bool(value) => Some(Value::Bool(*value)),
        RuntimeValue::Number(value) if value.is_finite() => {
            serde_json::Number::from_f64(*value).map(Value::Number)
        }
        RuntimeValue::String(value) => Some(Value::String(value.clone())),
        RuntimeValue::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(runtime_json(item).unwrap_or(Value::Null));
            }
            Some(Value::Array(out))
        }
        RuntimeValue::LocalArray(items) => {
            runtime_json(&RuntimeValue::Array(items.borrow().clone()))
        }
        RuntimeValue::LocalMap(entries) => {
            let entries = entries
                .borrow()
                .iter()
                .map(|(key, value)| {
                    Some(Value::Array(vec![runtime_json(key)?, runtime_json(value)?]))
                })
                .collect::<Option<Vec<_>>>()?;
            let mut out = Map::new();
            out.insert("$duiPureMap".into(), Value::Array(entries));
            Some(Value::Object(out))
        }
        RuntimeValue::Object(object) => {
            let mut out = Map::new();
            for (key, value) in &object.fields {
                if matches!(value, RuntimeValue::Undefined | RuntimeValue::Unknown) {
                    continue;
                }
                out.insert(key.clone(), runtime_json(value)?);
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}

fn truthy(value: &RuntimeValue) -> bool {
    match value {
        RuntimeValue::Unknown | RuntimeValue::Undefined | RuntimeValue::Null => false,
        RuntimeValue::Bool(value) => *value,
        RuntimeValue::Number(value) => *value != 0.0 && !value.is_nan(),
        RuntimeValue::String(value) => !value.is_empty(),
        RuntimeValue::Array(_)
        | RuntimeValue::LocalArray(_)
        | RuntimeValue::LocalMap(_)
        | RuntimeValue::Object(_)
        | RuntimeValue::NodeContent(_)
        | RuntimeValue::FunctionContent(_)
        | RuntimeValue::PureFunction(_) => true,
    }
}

fn scalar_strict_equal(left: &RuntimeValue, right: &RuntimeValue) -> bool {
    match (left, right) {
        (RuntimeValue::Undefined, RuntimeValue::Undefined) => true,
        (RuntimeValue::Null, RuntimeValue::Null) => true,
        (RuntimeValue::Bool(left), RuntimeValue::Bool(right)) => left == right,
        (RuntimeValue::Number(left), RuntimeValue::Number(right)) => left == right,
        (RuntimeValue::String(left), RuntimeValue::String(right)) => left == right,
        _ => false,
    }
}

fn is_scalar(value: &RuntimeValue) -> bool {
    matches!(
        value,
        RuntimeValue::Undefined
            | RuntimeValue::Null
            | RuntimeValue::Bool(_)
            | RuntimeValue::Number(_)
            | RuntimeValue::String(_)
    )
}

fn same_json(left: &RuntimeValue, right: &RuntimeValue) -> bool {
    match (left, right) {
        (RuntimeValue::Undefined, RuntimeValue::Undefined) => true,
        (RuntimeValue::Null, RuntimeValue::Null) => true,
        (RuntimeValue::Bool(a), RuntimeValue::Bool(b)) => a == b,
        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => {
            if a == &0.0 && b == &0.0 {
                a.is_sign_negative() == b.is_sign_negative()
            } else {
                a == b
            }
        }
        (RuntimeValue::String(a), RuntimeValue::String(b)) => a == b,
        (RuntimeValue::Array(a), RuntimeValue::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json(a, b))
        }
        (RuntimeValue::LocalArray(a), RuntimeValue::LocalArray(b)) => {
            Rc::ptr_eq(a, b)
                || same_json(
                    &RuntimeValue::Array(a.borrow().clone()),
                    &RuntimeValue::Array(b.borrow().clone()),
                )
        }
        (RuntimeValue::LocalArray(a), RuntimeValue::Array(b))
        | (RuntimeValue::Array(b), RuntimeValue::LocalArray(a)) => same_json(
            &RuntimeValue::Array(a.borrow().clone()),
            &RuntimeValue::Array(b.clone()),
        ),
        (RuntimeValue::LocalMap(a), RuntimeValue::LocalMap(b)) => {
            if Rc::ptr_eq(a, b) {
                true
            } else {
                let a = a.borrow();
                let b = b.borrow();
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|((ak, av), (bk, bv))| same_json(ak, bk) && same_json(av, bv))
            }
        }
        (RuntimeValue::Object(a), RuntimeValue::Object(b)) => {
            a.fields.len() == b.fields.len()
                && a.fields
                    .iter()
                    .all(|(key, a)| b.fields.get(key).is_some_and(|b| same_json(a, b)))
        }
        (RuntimeValue::NodeContent(a), RuntimeValue::NodeContent(b)) => Rc::ptr_eq(a, b),
        (RuntimeValue::FunctionContent(a), RuntimeValue::FunctionContent(b)) => Rc::ptr_eq(a, b),
        _ => false,
    }
}

fn lookup_path(value: &RuntimeValue, path: &[String]) -> Eval {
    let mut current = value.clone();
    for (index, key) in path.iter().enumerate() {
        let next = match &current {
            RuntimeValue::Object(object) => match object.fields.get(key) {
                Some(value) => Some(value.clone()),
                None if object.closed && index + 1 == path.len() => Some(RuntimeValue::Undefined),
                None => None,
            },
            RuntimeValue::String(text) if key == "length" => {
                Some(RuntimeValue::Number(text.encode_utf16().count() as f64))
            }
            RuntimeValue::Array(items) => {
                if key == "length" {
                    Some(RuntimeValue::Number(items.len() as f64))
                } else if let Ok(index) = key.parse::<usize>() {
                    items.get(index).cloned()
                } else {
                    None
                }
            }
            RuntimeValue::LocalArray(items) => {
                let items = items.borrow();
                if key == "length" || key == "size" {
                    Some(RuntimeValue::Number(items.len() as f64))
                } else if let Ok(index) = key.parse::<usize>() {
                    items.get(index).cloned()
                } else {
                    None
                }
            }
            RuntimeValue::LocalMap(entries) if key == "size" => {
                Some(RuntimeValue::Number(entries.borrow().len() as f64))
            }
            _ => None,
        };
        let Some(next) = next else {
            return Eval::unknown();
        };
        current = next;
    }
    if matches!(current, RuntimeValue::Unknown) {
        Eval::unknown()
    } else {
        Eval::known(current)
    }
}

fn object_get<'a>(value: &'a RuntimeValue, key: &str) -> Option<&'a RuntimeValue> {
    match value {
        RuntimeValue::Object(object) => object.fields.get(key),
        _ => None,
    }
}

fn array_items(value: &RuntimeValue) -> Option<Vec<RuntimeValue>> {
    match value {
        RuntimeValue::Array(items) => Some(items.clone()),
        RuntimeValue::LocalArray(items) => Some(items.borrow().clone()),
        _ => None,
    }
}

fn runtime_number(value: &RuntimeValue) -> Option<f64> {
    match value {
        RuntimeValue::Number(value) => Some(*value),
        _ => None,
    }
}

fn runtime_string(value: &RuntimeValue) -> Option<String> {
    match value {
        RuntimeValue::String(value) => Some(value.clone()),
        RuntimeValue::Number(value) if value.is_finite() => {
            if value.fract() == 0.0 {
                Some(format!("{}", *value as i64))
            } else {
                Some(value.to_string())
            }
        }
        _ => None,
    }
}

fn is_object(value: &RuntimeValue) -> bool {
    matches!(value, RuntimeValue::Object(_))
}

fn as_function_content(value: &RuntimeValue, scope: &Scope) -> Option<FunctionContent> {
    match value {
        RuntimeValue::FunctionContent(function) => Some((**function).clone()),
        RuntimeValue::Object(object) => {
            let kind = object.fields.get("kind")?;
            if !matches!(kind, RuntimeValue::String(kind) if kind == "renderFunction") {
                return None;
            }
            let json = runtime_json(value)?;
            let sm::Node::RenderFunction(node) = serde_json::from_value::<sm::Node>(json).ok()?
            else {
                return None;
            };
            Some(FunctionContent {
                parameters: node.parameters,
                nodes: node.children,
                scope: scope.clone(),
            })
        }
        _ => None,
    }
}

fn function_content_from_node(node: &sm::Node, scope: &Scope) -> Option<FunctionContent> {
    if let sm::Node::RenderFunction(function) = node {
        Some(FunctionContent {
            parameters: function.parameters.clone(),
            nodes: function.children.clone(),
            scope: scope.clone(),
        })
    } else {
        None
    }
}

fn replace_pure(input: &str, pattern: &RuntimeValue, replacement: &str) -> Option<String> {
    if replacement.contains('$') {
        return None;
    }
    if let RuntimeValue::String(pattern) = pattern {
        return Some(input.replacen(pattern, replacement, 1));
    }
    let RuntimeValue::Object(object) = pattern else {
        return None;
    };
    if !matches!(
        object.fields.get("$duiPureRegex"),
        Some(RuntimeValue::Bool(true))
    ) {
        return None;
    }
    let Some(RuntimeValue::String(pattern)) = object.fields.get("pattern") else {
        return None;
    };
    if !input.is_ascii() {
        return None;
    }
    let regex = regex::Regex::new(pattern).ok()?;
    let global = matches!(object.fields.get("global"), Some(RuntimeValue::Bool(true)));
    if global {
        Some(regex.replace_all(input, replacement).into_owned())
    } else {
        Some(regex.replace(input, replacement).into_owned())
    }
}

fn regex_test_pure(regex: &RuntimeValue, input: &str) -> Option<bool> {
    let RuntimeValue::Object(object) = regex else {
        return None;
    };
    if !matches!(
        object.fields.get("$duiPureRegex"),
        Some(RuntimeValue::Bool(true))
    ) {
        return None;
    }
    let Some(RuntimeValue::String(pattern)) = object.fields.get("pattern") else {
        return None;
    };
    // JavaScript regular expressions operate on UTF-16 text, while Rust strings are
    // Unicode scalar values. Restricting the proof to ASCII without line terminators
    // makes the accepted subset mean exactly the same existence test in both engines:
    // `\w`, `\d`, `\s` and `.` have no wider Unicode or line-terminator cases there,
    // and no capture or replacement semantics are interpreted.
    if !input.is_ascii() || input.bytes().any(|byte| matches!(byte, b'\n' | b'\r')) {
        return None;
    }
    regex::Regex::new(pattern)
        .ok()
        .map(|regex| regex.is_match(input))
}

fn string_index_of_utf16(input: &str, needle: &str, position: isize) -> isize {
    let haystack: Vec<u16> = input.encode_utf16().collect();
    let needle: Vec<u16> = needle.encode_utf16().collect();
    let start = usize::try_from(position.max(0)).unwrap_or(usize::MAX);
    if needle.is_empty() {
        return start.min(haystack.len()) as isize;
    }
    if start >= haystack.len() || needle.len() > haystack.len() {
        return -1;
    }
    for index in start..=haystack.len().saturating_sub(needle.len()) {
        if haystack[index..index + needle.len()] == needle[..] {
            return index as isize;
        }
    }
    -1
}

fn string_split_utf16(
    input: &str,
    separator: &str,
    limit: Option<usize>,
) -> Option<Vec<RuntimeValue>> {
    if separator.is_empty() {
        let units: Vec<u16> = input.encode_utf16().collect();
        let mut out = Vec::new();
        for unit in units {
            let value = String::from_utf16(&[unit]).ok()?;
            out.push(RuntimeValue::String(value));
        }
        if let Some(limit) = limit {
            out.truncate(limit);
        }
        return Some(out);
    }
    let mut parts: Vec<&str> = input.split(separator).collect();
    if let Some(limit) = limit {
        parts.truncate(limit);
    }
    Some(
        parts
            .into_iter()
            .map(|part| RuntimeValue::String(part.to_owned()))
            .collect(),
    )
}

fn string_char_at_utf16(input: &str, index: f64) -> Option<String> {
    if !index.is_finite() {
        return Some(String::new());
    }
    let index = index.trunc();
    if index < 0.0 {
        return Some(String::new());
    }
    let units: Vec<u16> = input.encode_utf16().collect();
    let index = usize::try_from(index as u128).ok()?;
    let unit = units.get(index)?;
    String::from_utf16(std::slice::from_ref(unit)).ok()
}

fn string_slice_utf16(input: &str, start: isize, end: Option<isize>) -> Option<String> {
    let units: Vec<u16> = input.encode_utf16().collect();
    let len = units.len() as isize;
    let clamp = |value: isize| {
        if value < 0 {
            (len + value).max(0)
        } else {
            value.min(len)
        }
    };
    let start = clamp(start) as usize;
    let end = clamp(end.unwrap_or(len)) as usize;
    if end <= start {
        return Some(String::new());
    }
    String::from_utf16(&units[start..end]).ok()
}

fn js_string(value: &RuntimeValue) -> Option<String> {
    match value {
        RuntimeValue::Undefined => Some("undefined".into()),
        RuntimeValue::Null => Some("null".into()),
        RuntimeValue::Bool(value) => Some(value.to_string()),
        RuntimeValue::String(value) => Some(value.clone()),
        RuntimeValue::Number(value) if value.is_finite() => {
            if *value == 0.0 || (value.abs() >= 1e-6 && value.abs() < 1e21) {
                if value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_991.0 {
                    Some(format!("{}", *value as i64))
                } else {
                    serde_json::Number::from_f64(*value).map(|n| n.to_string())
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

fn url_create_pure(input: &RuntimeValue, base: Option<&RuntimeValue>) -> Option<RuntimeValue> {
    let input = runtime_string(input)?;
    let parsed = if let Some(base) = base {
        let base_text = match base {
            RuntimeValue::String(value) => Some(value.clone()),
            RuntimeValue::Object(object) => match object.fields.get("href") {
                Some(RuntimeValue::String(value)) => Some(value.clone()),
                _ => None,
            },
            _ => None,
        }?;
        let base = url::Url::parse(&base_text).ok()?;
        base.join(&input).ok()?
    } else {
        url::Url::parse(&input).ok()?
    };
    let mut fields = BTreeMap::new();
    let insert = |fields: &mut BTreeMap<String, RuntimeValue>, key: &str, value: String| {
        fields.insert(key.into(), RuntimeValue::String(value));
    };
    insert(&mut fields, "href", parsed.as_str().to_owned());
    insert(&mut fields, "origin", parsed.origin().ascii_serialization());
    insert(&mut fields, "pathname", parsed.path().to_owned());
    insert(
        &mut fields,
        "search",
        parsed
            .query()
            .map(|query| format!("?{query}"))
            .unwrap_or_default(),
    );
    insert(
        &mut fields,
        "hash",
        parsed
            .fragment()
            .map(|fragment| format!("#{fragment}"))
            .unwrap_or_default(),
    );
    Some(RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    })))
}

fn json_stringify_pure(value: &RuntimeValue, in_array: bool) -> Option<String> {
    match value {
        RuntimeValue::Undefined => in_array.then(|| "null".to_owned()),
        RuntimeValue::Null => Some("null".into()),
        RuntimeValue::Bool(value) => Some(value.to_string()),
        RuntimeValue::String(value) => serde_json::to_string(value).ok(),
        RuntimeValue::Number(value) => {
            if !value.is_finite() {
                return Some("null".into());
            }
            if *value == 0.0 {
                return Some("0".into());
            }
            serde_json::Number::from_f64(*value).map(|number| number.to_string())
        }
        RuntimeValue::Array(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                parts.push(json_stringify_pure(item, true)?);
            }
            Some(format!("[{}]", parts.join(",")))
        }
        RuntimeValue::LocalArray(items) => {
            let items = items.borrow();
            let mut parts = Vec::with_capacity(items.len());
            for item in items.iter() {
                parts.push(json_stringify_pure(item, true)?);
            }
            Some(format!("[{}]", parts.join(",")))
        }
        _ => None,
    }
}

fn js_number(value: &RuntimeValue) -> Option<f64> {
    match value {
        RuntimeValue::Undefined => Some(f64::NAN),
        RuntimeValue::Null => Some(0.0),
        RuntimeValue::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        RuntimeValue::Number(value) => Some(*value),
        RuntimeValue::String(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                Some(0.0)
            } else {
                trimmed.parse::<f64>().ok().or(Some(f64::NAN))
            }
        }
        _ => None,
    }
}

fn exact_fixed_decimal_tie(value: f64, digits: i32) -> bool {
    if value == 0.0 || !value.is_finite() {
        return false;
    }
    let bits = value.abs().to_bits();
    let exponent_bits = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1_u64 << 52) - 1);
    let (mantissa, exponent) = if exponent_bits == 0 {
        (fraction, -1074)
    } else {
        ((1_u64 << 52) | fraction, exponent_bits - 1075)
    };
    mantissa.trailing_zeros() as i32 + exponent + digits + 1 == 0
}

fn round_fixed_decimal_tie_away(value: f64, digits: usize) -> Option<String> {
    let precise = format!("{:.*}", digits + 1, value.abs());
    let point = precise.find('.')?;
    let mut digits_text = precise
        .bytes()
        .filter(|byte| *byte != b'.')
        .collect::<Vec<_>>();
    let mut position = point as isize + digits as isize - 1;
    let mut carried = false;
    while position >= 0 {
        let digit = &mut digits_text[position as usize];
        if *digit == b'9' {
            *digit = b'0';
            position -= 1;
        } else {
            *digit += 1;
            break;
        }
    }
    if position < 0 {
        digits_text.insert(0, b'1');
        carried = true;
    }
    digits_text.pop();
    let point = point + usize::from(carried);
    let mut out = String::new();
    for (index, byte) in digits_text.iter().enumerate() {
        if digits > 0 && index == point {
            out.push('.');
        }
        out.push(*byte as char);
    }
    Some(out)
}

fn js_to_fixed(value: f64, digits: f64) -> Option<String> {
    if !value.is_finite()
        || !digits.is_finite()
        || digits.fract() != 0.0
        || !(0.0..=100.0).contains(&digits)
        || value.abs() >= 1e21
    {
        return None;
    }
    let digits = digits as usize;
    if value == 0.0 {
        return Some(if digits == 0 {
            "0".to_owned()
        } else {
            format!("0.{}", "0".repeat(digits))
        });
    }
    let magnitude = if exact_fixed_decimal_tie(value, digits as i32) {
        round_fixed_decimal_tie_away(value, digits)?
    } else {
        format!("{:.*}", digits, value.abs())
    };
    Some(if value < 0.0 {
        format!("-{magnitude}")
    } else {
        magnitude
    })
}

fn type_of(value: &RuntimeValue) -> &'static str {
    match value {
        RuntimeValue::Unknown | RuntimeValue::Undefined => "undefined",
        RuntimeValue::Null
        | RuntimeValue::Array(_)
        | RuntimeValue::LocalArray(_)
        | RuntimeValue::LocalMap(_)
        | RuntimeValue::Object(_) => "object",
        RuntimeValue::Bool(_) => "boolean",
        RuntimeValue::Number(_) => "number",
        RuntimeValue::String(_) => "string",
        RuntimeValue::NodeContent(_)
        | RuntimeValue::FunctionContent(_)
        | RuntimeValue::PureFunction(_) => "function",
    }
}

fn form_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let hex = |byte: u8| -> Option<u8> {
                    match byte {
                        b'0'..=b'9' => Some(byte - b'0'),
                        b'a'..=b'f' => Some(byte - b'a' + 10),
                        b'A'..=b'F' => Some(byte - b'A' + 10),
                        _ => None,
                    }
                };
                out.push(hex(bytes[index + 1])? * 16 + hex(bytes[index + 2])?);
                index += 3;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

fn url_search_param(input: &str, wanted: &str) -> Option<Option<String>> {
    let query = input.strip_prefix('?').unwrap_or(input);
    for part in query.split('&') {
        if part.is_empty() {
            continue;
        }
        let (key, value) = part.split_once('=').unwrap_or((part, ""));
        if form_decode(key).as_deref() == Some(wanted) {
            return Some(Some(form_decode(value)?));
        }
    }
    Some(None)
}

fn spread_marker(items: Vec<RuntimeValue>) -> RuntimeValue {
    let mut fields = BTreeMap::new();
    fields.insert("$duiPureSpread".to_owned(), RuntimeValue::Array(items));
    RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    }))
}

fn marker_object(key: &str, value: RuntimeValue) -> RuntimeValue {
    let mut fields = BTreeMap::new();
    fields.insert(key.to_owned(), value);
    RuntimeValue::Object(Rc::new(RuntimeObject {
        excluded_keys: BTreeSet::new(),
        fields,
        closed: true,
    }))
}

fn url_params_marker(input: String) -> RuntimeValue {
    marker_object("$duiUrlSearchParams", RuntimeValue::String(input))
}

fn map_entries(value: &RuntimeValue) -> Option<Vec<(RuntimeValue, RuntimeValue)>> {
    if let RuntimeValue::LocalMap(entries) = value {
        return Some(entries.borrow().clone());
    }
    let RuntimeValue::Object(object) = value else {
        return None;
    };
    if object.fields.len() != 1 {
        return None;
    }
    let Some(RuntimeValue::Array(entries)) = object.fields.get("$duiPureMap") else {
        return None;
    };
    entries
        .iter()
        .map(|entry| match entry {
            RuntimeValue::Array(pair) if pair.len() == 2 => {
                Some((pair[0].clone(), pair[1].clone()))
            }
            _ => None,
        })
        .collect()
}

fn source_excerpt(text: &str, limit: usize) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= limit {
        return compact;
    }
    let mut out: String = compact.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn expr_label(expr: &sm::Expr) -> String {
    match expr {
        sm::Expr::Literal { value } => Value::clone(value).to_string(),
        sm::Expr::StaticAsset { path, .. } => format!("static asset {path}"),
        sm::Expr::Environment { fact, .. } => match fact {
            sm::EnvironmentFact::Language => "language".to_owned(),
            sm::EnvironmentFact::Languages => "languages".to_owned(),
            sm::EnvironmentFact::ResourceAvailability => "resource availability".to_owned(),
        },
        sm::Expr::ViewportMatches { .. } | sm::Expr::ViewportMedia { .. } => {
            "viewport media query".to_owned()
        }
        sm::Expr::ViewportWidth | sm::Expr::ViewportHeight => "viewport size".to_owned(),
        sm::Expr::Template { .. } => "render function".to_owned(),
        sm::Expr::RegistryClass { registry_class } => {
            format!("{} class helper", registry_class.package)
        }
        sm::Expr::NodeValue { .. } => "element".to_owned(),
        sm::Expr::Undefined => "undefined".to_owned(),
        sm::Expr::Entries { source } | sm::Expr::MapPairs { source } => expr_label(source),
        sm::Expr::Function { .. } => "pure function".to_owned(),
        sm::Expr::Program { .. } => "local program".to_owned(),
        sm::Expr::Call { callee, .. } => format!("{}()", expr_label(callee)),
        sm::Expr::Builtin { name, .. } => name.clone(),
        sm::Expr::SelectRows { source, first, .. } => {
            format!(
                "{}{}",
                expr_label(source),
                if *first { ".find" } else { ".filter" }
            )
        }
        sm::Expr::Project { source, .. } => format!("{}.map", expr_label(source)),
        sm::Expr::Array { items } => format!(
            "[{}]",
            items.iter().map(expr_label).collect::<Vec<_>>().join(", ")
        ),
        sm::Expr::Context { context, path, .. } => {
            let mut parts = vec![context.clone()];
            parts.extend(path.iter().cloned());
            parts.join(".")
        }
        sm::Expr::Record { .. } => "record".to_owned(),
        sm::Expr::Opaque { text, .. } => {
            if text.chars().count() > 42 {
                let mut out: String = text.chars().take(41).collect();
                out.push('…');
                out
            } else {
                text.clone()
            }
        }
        sm::Expr::Unary { operator, value } => format!("{operator}{}", expr_label(value)),
        sm::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => format!(
            "{} ? {} : {}",
            expr_label(condition),
            expr_label(consequent),
            expr_label(alternate)
        ),
        sm::Expr::Binary {
            operator,
            left,
            right,
        } => format!("{}{}{}", expr_label(left), operator, expr_label(right)),
        sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
            format!("{}[{}]", expr_label(object), expr_label(key))
        }
        sm::Expr::Object { properties } => format!(
            "{{{}}}",
            properties
                .iter()
                .map(|(key, value)| format!("{key}:{}", expr_label(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        sm::Expr::Slot { slot, path }
        | sm::Expr::Item { list: slot, path }
        | sm::Expr::Binding { name: slot, path } => {
            let base = slot
                .rsplit('#')
                .next()
                .and_then(|part| part.rsplit('.').next())
                .unwrap_or(slot);
            if path.is_empty() {
                base.to_owned()
            } else {
                format!("{}.{}", base, path.join("."))
            }
        }
    }
}

fn opaque_subject(text: &str) -> String {
    let trimmed = text.trim_start_matches(['!', '(', '+', '-', '~', ' ']);
    let mut end = 0;
    for (index, ch) in trimmed.char_indices() {
        if ch == '_' || ch == '$' || ch.is_alphanumeric() {
            end = index + ch.len_utf8();
        } else {
            break;
        }
    }
    if end > 0 {
        source_excerpt(&trimmed[..end], 42)
    } else if trimmed.starts_with(['\'', '"', '`']) {
        "text".to_owned()
    } else {
        "expression".to_owned()
    }
}

/// Short renderer-facing label for an unresolved expression. This is structural model
/// data, never recovered by parsing the diagnostic reason string.
fn placeholder_subject(expr: &sm::Expr) -> String {
    match expr {
        sm::Expr::Slot { .. } | sm::Expr::Item { .. } | sm::Expr::Binding { .. } => {
            expr_label(expr)
        }
        sm::Expr::Context { context, .. } => source_excerpt(context, 42),
        sm::Expr::Opaque { text, .. } => opaque_subject(text),
        sm::Expr::Conditional { condition, .. } => placeholder_subject(condition),
        sm::Expr::Unary { value, .. } => placeholder_subject(value),
        sm::Expr::Binary { left, right, .. } => {
            let subject = placeholder_subject(left);
            if matches!(subject.as_str(), "value" | "number" | "expression") {
                placeholder_subject(right)
            } else {
                subject
            }
        }
        sm::Expr::Index { object, .. } | sm::Expr::OptionalIndex { object, .. } => {
            placeholder_subject(object)
        }
        sm::Expr::SelectRows { source, .. }
        | sm::Expr::Project { source, .. }
        | sm::Expr::Entries { source }
        | sm::Expr::MapPairs { source } => placeholder_subject(source),
        sm::Expr::Array { .. } => "array".to_owned(),
        sm::Expr::Object { .. } | sm::Expr::Record { .. } => "record".to_owned(),
        sm::Expr::Template { .. } => "render".to_owned(),
        sm::Expr::NodeValue { .. } => "element".to_owned(),
        sm::Expr::ViewportMatches { .. } | sm::Expr::ViewportMedia { .. } => "viewport".to_owned(),
        sm::Expr::ViewportWidth | sm::Expr::ViewportHeight => "viewport".to_owned(),
        sm::Expr::RegistryClass { .. } => "class".to_owned(),
        sm::Expr::Literal { .. } => "value".to_owned(),
        sm::Expr::StaticAsset { .. } => "static asset".to_owned(),
        sm::Expr::Environment { .. } => "environment".to_owned(),
        sm::Expr::Function { .. } => "function".to_owned(),
        sm::Expr::Program { .. } => "value".to_owned(),
        sm::Expr::Call { callee, .. } => placeholder_subject(callee),
        sm::Expr::Builtin { .. } => "value".to_owned(),
        sm::Expr::Undefined => "undefined".to_owned(),
    }
}

fn media_length_px(text: &str, initial_font_size: f64) -> Option<f64> {
    let text = text.trim().to_ascii_lowercase();
    if text == "0" {
        return Some(0.0);
    }
    for (suffix, scale) in [
        ("px", 1.0),
        ("rem", initial_font_size),
        ("em", initial_font_size),
    ] {
        if let Some(number) = text.strip_suffix(suffix) {
            let value = number.trim().parse::<f64>().ok()?;
            return value.is_finite().then_some(value * scale);
        }
    }
    None
}

fn media_range_feature(feature: &str, viewport: Viewport) -> Option<bool> {
    let parts = feature.split_whitespace().collect::<Vec<_>>();
    let length = |text: &str| media_length_px(text, viewport.initial_font_size);
    let dimension = |name: &str| match name {
        "width" => Some(viewport.width),
        "height" => viewport.height,
        _ => None,
    };
    let compare = |actual: f64, op: &str, bound: f64| match op {
        "<" => actual < bound,
        "<=" => actual <= bound,
        ">" => actual > bound,
        ">=" => actual >= bound,
        _ => false,
    };
    match parts.as_slice() {
        [name, op, bound] if matches!(*op, "<" | "<=" | ">" | ">=") => {
            Some(compare(dimension(name)?, op, length(bound)?))
        }
        [bound, op, name] if matches!(*op, "<" | "<=" | ">" | ">=") => {
            // In range syntax the operator faces the dimension: 400px <= width means width >= 400px.
            let reversed = match *op {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                _ => "<=",
            };
            Some(compare(dimension(name)?, reversed, length(bound)?))
        }
        [lower, lower_op, name, upper_op, upper]
            if matches!(*lower_op, "<" | "<=") && matches!(*upper_op, "<" | "<=") =>
        {
            let actual = dimension(name)?;
            let lower = length(lower)?;
            let upper = length(upper)?;
            let lower_ok = if *lower_op == "<" {
                actual > lower
            } else {
                actual >= lower
            };
            let upper_ok = if *upper_op == "<" {
                actual < upper
            } else {
                actual <= upper
            };
            Some(lower_ok && upper_ok)
        }
        _ => None,
    }
}

fn media_feature_matches(feature: &str, viewport: Viewport) -> Option<bool> {
    let feature = feature.trim().to_ascii_lowercase();
    if let Some((name, raw_value)) = feature.split_once(':') {
        let name = name.trim();
        let value = raw_value.trim();
        if name == "prefers-color-scheme" {
            let wanted = match value {
                "light" => sm::ColorScheme::Light,
                "dark" => sm::ColorScheme::Dark,
                _ => return None,
            };
            return viewport
                .media
                .prefers_color_scheme
                .or(viewport.color_scheme)
                .map(|actual| actual == wanted);
        }
        let length = media_length_px(value, viewport.initial_font_size)?;
        let actual = if name.ends_with("width") || name == "width" {
            viewport.width
        } else if name.ends_with("height") || name == "height" {
            viewport.height?
        } else {
            return None;
        };
        return Some(match name {
            "min-width" | "min-height" => actual >= length,
            "max-width" | "max-height" => actual <= length,
            "width" | "height" => actual == length,
            _ => return None,
        });
    }
    media_range_feature(&feature, viewport)
}

/// Evaluate a bounded media-query subset exactly. Any unknown logic or feature makes the
/// whole query unresolved unless another comma alternative is already true.
fn media_query_matches(query: &str, viewport: Viewport) -> Option<bool> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return None;
    }
    let mut all_false = true;
    for alternative in query.split(',') {
        let mut alternative = alternative.trim();
        if alternative.is_empty() || alternative.starts_with("not ") {
            all_false = false;
            continue;
        }
        if let Some(rest) = alternative.strip_prefix("only ") {
            alternative = rest.trim();
        }
        for prefix in ["all and ", "screen and "] {
            if let Some(rest) = alternative.strip_prefix(prefix) {
                alternative = rest.trim();
            }
        }
        if matches!(alternative, "all" | "screen") {
            return Some(true);
        }
        let mut known = true;
        let mut matched = true;
        for term in alternative.split(" and ") {
            let term = term.trim();
            if term.is_empty() {
                known = false;
                break;
            }
            let Some(inner) = term
                .strip_prefix('(')
                .and_then(|term| term.strip_suffix(')'))
            else {
                known = false;
                break;
            };
            let Some(feature) = media_feature_matches(inner, viewport) else {
                known = false;
                break;
            };
            matched &= feature;
        }
        if known {
            if matched {
                return Some(true);
            }
        } else {
            all_false = false;
        }
    }
    all_false.then_some(false)
}

fn expr_has_viewport_read(expr: &sm::Expr) -> bool {
    match expr {
        sm::Expr::ViewportMatches { .. }
        | sm::Expr::ViewportMedia { .. }
        | sm::Expr::ViewportWidth
        | sm::Expr::ViewportHeight => true,
        sm::Expr::Array { items } => items.iter().any(expr_has_viewport_read),
        sm::Expr::Object { properties } => properties.values().any(expr_has_viewport_read),
        sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
            expr_has_viewport_read(object) || expr_has_viewport_read(key)
        }
        sm::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => {
            expr_has_viewport_read(condition)
                || expr_has_viewport_read(consequent)
                || expr_has_viewport_read(alternate)
        }
        sm::Expr::Unary { value, .. } => expr_has_viewport_read(value),
        sm::Expr::Binary { left, right, .. } => {
            expr_has_viewport_read(left) || expr_has_viewport_read(right)
        }
        sm::Expr::Opaque { reads, .. } => reads.iter().any(expr_has_viewport_read),
        sm::Expr::Record { base, fields } => {
            base.as_deref().is_some_and(expr_has_viewport_read)
                || fields.values().any(expr_has_viewport_read)
        }
        sm::Expr::Project { source, body, .. } => {
            expr_has_viewport_read(source) || expr_has_viewport_read(body)
        }
        sm::Expr::SelectRows { source, equals, .. } => {
            expr_has_viewport_read(source) || expr_has_viewport_read(equals)
        }
        sm::Expr::Entries { source } | sm::Expr::MapPairs { source } => {
            expr_has_viewport_read(source)
        }
        sm::Expr::Function { body, .. } => expr_has_viewport_read(body),
        sm::Expr::Program { statements } => statements.iter().any(|statement| match statement {
            sm::ProgramStatement::Declare { value, .. } => {
                value.as_ref().is_some_and(expr_has_viewport_read)
            }
            sm::ProgramStatement::Assign { value, .. } => expr_has_viewport_read(value),
            sm::ProgramStatement::Evaluate { expression } => expr_has_viewport_read(expression),
            sm::ProgramStatement::If {
                condition,
                consequent,
                alternate,
            } => {
                expr_has_viewport_read(condition)
                    || consequent.iter().any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
                    || alternate.iter().any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
            }
            sm::ProgramStatement::ForOf { source, body, .. } => {
                expr_has_viewport_read(source)
                    || body.iter().any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
            }
            sm::ProgramStatement::For {
                init,
                condition,
                update,
                body,
            } => {
                init.iter().any(|statement| {
                    expr_has_viewport_read(&sm::Expr::Program {
                        statements: vec![statement.clone()],
                    })
                }) || condition.as_ref().is_some_and(expr_has_viewport_read)
                    || update.iter().chain(body.iter()).any(|statement| {
                        expr_has_viewport_read(&sm::Expr::Program {
                            statements: vec![statement.clone()],
                        })
                    })
            }
            sm::ProgramStatement::Continue | sm::ProgramStatement::Break => false,
            sm::ProgramStatement::Return { value } => {
                value.as_ref().is_some_and(expr_has_viewport_read)
            }
            sm::ProgramStatement::Push { target, values } => {
                expr_has_viewport_read(target) || values.iter().any(expr_has_viewport_read)
            }
            sm::ProgramStatement::SetAdd { target, value } => {
                expr_has_viewport_read(target) || expr_has_viewport_read(value)
            }
            sm::ProgramStatement::MapSet { target, key, value } => {
                expr_has_viewport_read(target)
                    || expr_has_viewport_read(key)
                    || expr_has_viewport_read(value)
            }
        }),
        sm::Expr::Call { callee, arguments } => {
            expr_has_viewport_read(callee) || arguments.iter().any(expr_has_viewport_read)
        }
        sm::Expr::Builtin { arguments, .. } => arguments.iter().any(expr_has_viewport_read),
        _ => false,
    }
}

struct ComponentProps {
    values: BTreeMap<String, RuntimeValue>,
    unproven: BTreeMap<String, String>,
    class_values: BTreeMap<String, class_expr::ClassText>,
}

struct ComponentExpansionContext {
    contexts: Option<Rc<BTreeMap<String, Eval>>>,
    open_props: bool,
    viewport: Option<Viewport>,
    route_outlet: Option<Rc<RouteOutlet>>,
}

struct ElementInput<'a> {
    id: &'a str,
    tag: &'a str,
    role: Option<sm::ElementRole>,
    role_provenance: Option<&'a sm::ElementRoleProvenance>,
    module: Option<String>,
    package: Option<String>,
    prop_sources: &'a [sm::Expr],
    props: &'a BTreeMap<String, sm::Expr>,
    class_evidence: Option<&'a sm::ElementClassEvidence>,
    style: &'a [sm::StyleDeclaration],
    unresolved_style: &'a [sm::UnresolvedStyle],
    unmodeled_style: &'a [sm::UnmodeledStyle],
    children: &'a [sm::Node],
    shadow_root: Option<&'a sm::ShadowRoot>,
    drawing: Option<&'a sm::Drawing>,
    location: &'a sm::Location,
}

#[derive(Clone, Default)]
pub(crate) struct DomFacts {
    attrs_closed: bool,
    style_complete: bool,
    host: Option<String>,
}

struct Expander<'a> {
    static_expansion: bool,
    selection: Option<selection::Selection>,
    executed_document: bool,
    components: BTreeMap<String, &'a sm::Component>,
    slot_declarations: BTreeMap<String, &'a sm::Slot>,
    edge_ids_by_from: BTreeMap<String, Vec<String>>,
    edge_targets_by_id: BTreeMap<String, &'a sm::Expr>,
    edge_target_values: BTreeMap<String, Vec<Option<Value>>>,
    values: &'a InputValues,
    report: ExpandReport,
    viewport_values: Vec<sm::MockValue>,
    dom_facts: BTreeMap<String, DomFacts>,
    dom_instance_source_ids: BTreeMap<String, String>,
    next_dom_instance: usize,
    runtime_elements: usize,
}

struct TableRuntime {
    count: usize,
    rows: Vec<RuntimeValue>,
    metadata: RuntimeValue,
}

impl<'a> Expander<'a> {
    fn bind_pure_parameters(
        scope: &mut Scope,
        parameters: &[sm::BindingPattern],
        arguments: &[Option<Eval>],
    ) {
        for (index, parameter) in parameters.iter().enumerate() {
            if let sm::BindingPattern::Rest { .. } = parameter {
                let rest = &arguments[index.min(arguments.len())..];
                let argument = if rest
                    .iter()
                    .all(|value| value.as_ref().is_some_and(|value| value.known))
                {
                    Some(Eval::known(RuntimeValue::LocalArray(Rc::new(
                        RefCell::new(
                            rest.iter()
                                .filter_map(|value| value.as_ref().map(|value| value.value.clone()))
                                .collect(),
                        ),
                    ))))
                } else {
                    None
                };
                Self::bind_pure_parameter(scope, parameter, argument);
            } else {
                Self::bind_pure_parameter(
                    scope,
                    parameter,
                    arguments.get(index).cloned().flatten(),
                );
            }
        }
    }

    fn bind_pure_parameter(
        scope: &mut Scope,
        parameter: &sm::BindingPattern,
        argument: Option<Eval>,
    ) {
        fn pattern_names(pattern: &sm::BindingPattern, out: &mut BTreeSet<String>) {
            match pattern {
                sm::BindingPattern::Identifier { name } | sm::BindingPattern::Rest { name } => {
                    out.insert(name.clone());
                }
                sm::BindingPattern::Default { pattern, .. } => pattern_names(pattern, out),
                sm::BindingPattern::Object {
                    properties, rest, ..
                } => {
                    out.extend(properties.values().cloned());
                    if let Some(rest) = rest {
                        out.insert(rest.clone());
                    }
                }
                sm::BindingPattern::Array { items, rest } => {
                    out.extend(items.iter().cloned());
                    if let Some(rest) = rest {
                        out.insert(rest.clone());
                    }
                }
            }
        }
        pattern_names(parameter, &mut scope.pure_parameters);
        match parameter {
            sm::BindingPattern::Identifier { name } => {
                scope.bindings.remove(name);
                if let Some(argument) = argument
                    && argument.known
                {
                    scope.bindings.insert(name.clone(), argument.value);
                }
            }
            sm::BindingPattern::Rest { name } => {
                scope.bindings.remove(name);
                if let Some(argument) = argument
                    && argument.known
                {
                    scope.bindings.insert(name.clone(), argument.value);
                }
            }
            sm::BindingPattern::Default { pattern, default } => {
                let missing = match &argument {
                    None => true,
                    Some(argument) => {
                        argument.known && matches!(argument.value, RuntimeValue::Undefined)
                    }
                };
                let argument = if missing {
                    default
                        .clone()
                        .map(|value| Eval::known(exact_json_runtime(&value)))
                } else {
                    argument
                };
                Self::bind_pure_parameter(scope, pattern, argument);
            }
            sm::BindingPattern::Object {
                properties,
                rest,
                defaults,
                unsupported_defaults,
            } => {
                let object = argument
                    .filter(|argument| argument.known)
                    .and_then(|argument| match argument.value {
                        RuntimeValue::Object(object) => Some(object),
                        _ => None,
                    });
                for (key, name) in properties {
                    scope.bindings.remove(name);
                    let Some(object) = &object else {
                        continue;
                    };
                    let value = object.fields.get(key).cloned().or_else(|| {
                        if object.fields.contains_key(key) {
                            None
                        } else if object.closed {
                            Some(RuntimeValue::Undefined)
                        } else {
                            None
                        }
                    });
                    let value = match value {
                        Some(RuntimeValue::Undefined) | None => {
                            if unsupported_defaults.contains(key) {
                                None
                            } else {
                                defaults.get(key).map(exact_json_runtime).or(value)
                            }
                        }
                        value => value,
                    };
                    if let Some(value) = value
                        && !matches!(value, RuntimeValue::Unknown)
                    {
                        scope.bindings.insert(name.clone(), value);
                    }
                }
                if let Some(rest) = rest {
                    scope.bindings.remove(rest);
                    if let Some(object) = &object {
                        let fields = object
                            .fields
                            .iter()
                            .filter(|(key, _)| !properties.contains_key(*key))
                            .map(|(key, value)| (key.clone(), value.clone()))
                            .collect();
                        let mut excluded_keys = object.excluded_keys.clone();
                        excluded_keys.extend(properties.keys().cloned());
                        scope.bindings.insert(
                            rest.clone(),
                            RuntimeValue::Object(Rc::new(RuntimeObject {
                                excluded_keys,
                                fields,
                                closed: object.closed,
                            })),
                        );
                    }
                }
            }
            sm::BindingPattern::Array { items, rest } => {
                let values = argument
                    .filter(|argument| argument.known)
                    .and_then(|argument| array_items(&argument.value));
                for (index, name) in items.iter().enumerate() {
                    scope.bindings.remove(name);
                    if let Some(values) = &values {
                        scope.bindings.insert(
                            name.clone(),
                            values
                                .get(index)
                                .cloned()
                                .unwrap_or(RuntimeValue::Undefined),
                        );
                    }
                }
                if let Some(rest) = rest {
                    scope.bindings.remove(rest);
                    if let Some(values) = &values {
                        scope.bindings.insert(
                            rest.clone(),
                            RuntimeValue::Array(values.iter().skip(items.len()).cloned().collect()),
                        );
                    }
                }
            }
        }
    }

    fn eval_builtin(&mut self, name: &str, values: Vec<RuntimeValue>, budget: &mut usize) -> Eval {
        let string_arg = |index: usize| match values.get(index) {
            Some(RuntimeValue::String(value)) => Some(value.clone()),
            _ => None,
        };
        match name {
            "encodeURIComponent" => string_arg(0)
                .map(|value| {
                    let mut out = String::new();
                    for byte in value.as_bytes() {
                        let c = *byte as char;
                        if c.is_ascii_alphanumeric()
                            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
                        {
                            out.push(c);
                        } else {
                            out.push_str(&format!("%{byte:02X}"));
                        }
                    }
                    Eval::known(RuntimeValue::String(out))
                })
                .unwrap_or_else(Eval::unknown),
            "trim" => string_arg(0)
                .map(|value| Eval::known(RuntimeValue::String(value.trim().to_owned())))
                .unwrap_or_else(Eval::unknown),
            "toLowerCase" | "toUpperCase" => string_arg(0)
                .and_then(|value| {
                    value.is_ascii().then(|| {
                        Eval::known(RuntimeValue::String(if name == "toLowerCase" {
                            value.to_ascii_lowercase()
                        } else {
                            value.to_ascii_uppercase()
                        }))
                    })
                })
                .unwrap_or_else(Eval::unknown),
            "startsWith" | "endsWith" => match (string_arg(0), string_arg(1)) {
                (Some(value), Some(needle)) if values.len() == 2 => {
                    Eval::known(RuntimeValue::Bool(if name == "startsWith" {
                        value.starts_with(&needle)
                    } else {
                        value.ends_with(&needle)
                    }))
                }
                _ => Eval::unknown(),
            },
            "charAt" => match (string_arg(0), values.get(1)) {
                (Some(value), Some(RuntimeValue::Number(index))) if values.len() == 2 => {
                    string_char_at_utf16(&value, *index)
                        .map(|value| Eval::known(RuntimeValue::String(value)))
                        .unwrap_or_else(Eval::unknown)
                }
                _ => Eval::unknown(),
            },
            "replace" => {
                let (Some(input), Some(pattern), Some(replacement)) =
                    (string_arg(0), values.get(1).cloned(), string_arg(2))
                else {
                    return Eval::unknown();
                };
                if replacement.contains('$') {
                    return Eval::unknown();
                }
                replace_pure(&input, &pattern, &replacement)
                    .map(|value| Eval::known(RuntimeValue::String(value)))
                    .unwrap_or_else(Eval::unknown)
            }
            "match" => {
                let (Some(input), Some(RuntimeValue::Object(regex))) =
                    (string_arg(0), values.get(1))
                else {
                    return Eval::unknown();
                };
                if !matches!(
                    regex.fields.get("$duiPureRegex"),
                    Some(RuntimeValue::Bool(true))
                ) || !matches!(regex.fields.get("global"), Some(RuntimeValue::Bool(true)))
                {
                    return Eval::unknown();
                }
                let Some(RuntimeValue::String(pattern)) = regex.fields.get("pattern") else {
                    return Eval::unknown();
                };
                // Global String.prototype.match returns the full matches only. Capture groups,
                // empty matches and non-ASCII input have JS/Rust regex differences outside this
                // subset, so they stay unknown rather than approximate.
                // https://tc39.es/ecma262/#sec-string.prototype.match
                if !input.is_ascii() {
                    return Eval::unknown();
                }
                let Some(regex) = regex::Regex::new(pattern).ok() else {
                    return Eval::unknown();
                };
                if regex.captures_len() != 1 || regex.is_match("") {
                    return Eval::unknown();
                }
                let matches: Vec<RuntimeValue> = regex
                    .find_iter(&input)
                    .map(|found| RuntimeValue::String(found.as_str().to_owned()))
                    .collect();
                if matches.is_empty() {
                    Eval::known(RuntimeValue::Null)
                } else {
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(matches))))
                }
            }
            "regexTest" => {
                let (Some(regex), Some(input)) = (values.first().cloned(), string_arg(1)) else {
                    return Eval::unknown();
                };
                regex_test_pure(&regex, &input)
                    .map(|value| Eval::known(RuntimeValue::Bool(value)))
                    .unwrap_or_else(Eval::unknown)
            }
            "round" | "math.round" => match values.first() {
                Some(RuntimeValue::Number(value)) if value.is_finite() => {
                    let rounded = (*value + 0.5).floor();
                    let rounded = if rounded == 0.0 && value.is_sign_negative() {
                        -0.0
                    } else {
                        rounded
                    };
                    Eval::known(RuntimeValue::Number(rounded))
                }
                _ => Eval::unknown(),
            },
            "math.abs" | "math.ceil" | "math.floor" | "math.sqrt" => match values.first() {
                Some(RuntimeValue::Number(value)) if value.is_finite() => {
                    let value = match name {
                        "math.abs" => value.abs(),
                        "math.ceil" => value.ceil(),
                        "math.floor" => value.floor(),
                        _ => value.sqrt(),
                    };
                    Eval::known(RuntimeValue::Number(value))
                }
                _ => Eval::unknown(),
            },
            "math.min" | "math.max" => {
                if values.is_empty() {
                    return Eval::unknown();
                }
                let mut out = if name == "math.min" {
                    f64::INFINITY
                } else {
                    f64::NEG_INFINITY
                };
                for value in &values {
                    let Some(number) = runtime_number(value) else {
                        return Eval::unknown();
                    };
                    if number.is_nan() {
                        return Eval::known(RuntimeValue::Number(f64::NAN));
                    }
                    out = if name == "math.min" {
                        out.min(number)
                    } else {
                        out.max(number)
                    };
                }
                Eval::known(RuntimeValue::Number(out))
            }
            "math.hypot" => {
                let mut sum = 0.0;
                for value in &values {
                    let Some(number) = runtime_number(value) else {
                        return Eval::unknown();
                    };
                    if !number.is_finite() {
                        return Eval::unknown();
                    }
                    sum += number * number;
                }
                Eval::known(RuntimeValue::Number(sum.sqrt()))
            }
            "boolean" => values
                .first()
                .map(|value| Eval::known(RuntimeValue::Bool(truthy(value))))
                .unwrap_or_else(Eval::unknown),
            "string" => values
                .first()
                .and_then(js_string)
                .map(|value| Eval::known(RuntimeValue::String(value)))
                .unwrap_or_else(Eval::unknown),
            "nan" => Eval::known(RuntimeValue::Number(f64::NAN)),
            "infinity" => Eval::known(RuntimeValue::Number(f64::INFINITY)),
            "number" => values
                .first()
                .and_then(js_number)
                .map(|value| Eval::known(RuntimeValue::Number(value)))
                .unwrap_or_else(Eval::unknown),
            "number.toFixed" => {
                let Some(RuntimeValue::Number(value)) = values.first() else {
                    return Eval::unknown();
                };
                let Some(digits) = (if values.len() == 1 {
                    Some(0.0)
                } else {
                    values.get(1).and_then(js_number)
                }) else {
                    return Eval::unknown();
                };
                js_to_fixed(*value, digits)
                    .map(|value| Eval::known(RuntimeValue::String(value)))
                    .unwrap_or_else(Eval::unknown)
            }
            "number.isInteger" => values
                .first()
                .and_then(js_number)
                .map(|value| {
                    Eval::known(RuntimeValue::Bool(
                        value.is_finite() && value.fract() == 0.0,
                    ))
                })
                .unwrap_or_else(Eval::unknown),
            "number.isFinite" => values
                .first()
                .and_then(js_number)
                .map(|value| Eval::known(RuntimeValue::Bool(value.is_finite())))
                .unwrap_or_else(Eval::unknown),
            "array.isArray" => values
                .first()
                .map(|value| {
                    Eval::known(RuntimeValue::Bool(matches!(
                        value,
                        RuntimeValue::Array(_) | RuntimeValue::LocalArray(_)
                    )))
                })
                .unwrap_or_else(Eval::unknown),
            "spread" => values
                .first()
                .and_then(array_items)
                .map(|items| Eval::known(spread_marker(items)))
                .unwrap_or_else(Eval::unknown),
            "react.createElement" | "react.jsx" => {
                let (Some(tag), Some(props), Some(children)) =
                    (values.first(), values.get(1), values.get(2))
                else {
                    return Eval::unknown();
                };
                let mut fields = match props {
                    RuntimeValue::Null | RuntimeValue::Undefined => BTreeMap::new(),
                    RuntimeValue::Object(object) => object.fields.clone(),
                    _ => return Eval::unknown(),
                };
                // createElement copies children onto the props object. The automatic runtime
                // supplies them there already; the third compiled operand is undefined for it.
                if !matches!(children, RuntimeValue::Undefined) {
                    fields.insert("children".into(), children.clone());
                }
                Eval::known(runtime_element(
                    tag.clone(),
                    RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys: BTreeSet::new(),
                        fields,
                        closed: true,
                    })),
                ))
            }
            "objectSet" => match (values.first(), values.get(1), values.get(2)) {
                (
                    Some(RuntimeValue::Object(object)),
                    Some(RuntimeValue::String(key)),
                    Some(value),
                ) if !object.fields.keys().any(|field| field.starts_with("$dui")) => {
                    let mut fields = object.fields.clone();
                    fields.insert(key.clone(), value.clone());
                    let mut excluded_keys = object.excluded_keys.clone();
                    excluded_keys.remove(key);
                    Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys,
                        fields,
                        closed: object.closed,
                    })))
                }
                _ => Eval::unknown(),
            },
            "objectEntry" => match (values.first(), values.get(1)) {
                (Some(RuntimeValue::String(key)), Some(value)) => {
                    let mut fields = BTreeMap::new();
                    fields.insert(key.clone(), value.clone());
                    Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys: BTreeSet::new(),
                        fields,
                        closed: true,
                    })))
                }
                (Some(RuntimeValue::Number(key)), Some(value))
                    if key.fract() == 0.0 && key.is_finite() =>
                {
                    let mut fields = BTreeMap::new();
                    fields.insert((*key as u64).to_string(), value.clone());
                    Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                        excluded_keys: BTreeSet::new(),
                        fields,
                        closed: true,
                    })))
                }
                _ => Eval::unknown(),
            },
            "object" => {
                // JavaScript object spread is a left-to-right own-key merge. Nullish spread
                // inputs are ignored (ES2018, object spread semantics); non-objects stay unknown.
                let mut fields = BTreeMap::new();
                let mut closed = true;
                let mut inputs = Vec::new();
                for value in &values {
                    match value {
                        RuntimeValue::Null | RuntimeValue::Undefined => {}
                        RuntimeValue::Object(object) => {
                            closed &= object.closed;
                            fields.extend(object.fields.clone());
                            inputs.push(object.clone());
                        }
                        RuntimeValue::Bool(_) | RuntimeValue::Number(_) => {}
                        _ => return Eval::unknown(),
                    }
                }
                let excluded_keys = merged_excluded_keys(inputs.iter(), &fields, closed);
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys,
                    fields,
                    closed,
                })))
            }
            "array" => {
                let mut out = Vec::new();
                for value in &values {
                    if let RuntimeValue::Object(object) = value
                        && object.fields.len() == 1
                        && let Some(RuntimeValue::Array(items)) =
                            object.fields.get("$duiPureSpread")
                    {
                        out.extend(items.clone());
                    } else {
                        out.push(value.clone());
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "set" => {
                let mut out: Vec<RuntimeValue> = Vec::new();
                if let Some(value) = values.first() {
                    let Some(items) = array_items(value) else {
                        return Eval::unknown();
                    };
                    for item in items {
                        if !out.iter().any(|existing| same_json(existing, &item)) {
                            out.push(item.clone());
                        }
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "setAdd" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(value) = values.get(1) else {
                    return Eval::unknown();
                };
                let mut out = items.clone();
                if !out.iter().any(|existing| same_json(existing, value)) {
                    out.push(value.clone());
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "setHas" => {
                let Some(receiver) = values.first() else {
                    return Eval::unknown();
                };
                let Some(value) = values.get(1) else {
                    return Eval::unknown();
                };
                if let Some(entries) = map_entries(receiver) {
                    return Eval::known(RuntimeValue::Bool(
                        entries.iter().any(|(key, _)| same_json(key, value)),
                    ));
                }
                let Some(items) = array_items(receiver) else {
                    return Eval::unknown();
                };
                Eval::known(RuntimeValue::Bool(
                    items.iter().any(|existing| same_json(existing, value)),
                ))
            }
            "map.create" => {
                let mut out: Vec<(RuntimeValue, RuntimeValue)> = Vec::new();
                if let Some(value) = values.first() {
                    let Some(entries) = array_items(value) else {
                        return Eval::unknown();
                    };
                    for entry in entries {
                        let Some(pair) = array_items(&entry) else {
                            return Eval::unknown();
                        };
                        if pair.len() != 2 {
                            return Eval::unknown();
                        }
                        if let Some((_, existing)) =
                            out.iter_mut().find(|(key, _)| same_json(key, &pair[0]))
                        {
                            *existing = pair[1].clone();
                        } else {
                            out.push((pair[0].clone(), pair[1].clone()));
                        }
                    }
                }
                Eval::known(RuntimeValue::LocalMap(Rc::new(RefCell::new(out))))
            }
            "get" => {
                let Some(receiver) = values.first() else {
                    return Eval::unknown();
                };
                let Some(key) = values.get(1) else {
                    return Eval::unknown();
                };
                if let Some(entries) = map_entries(receiver) {
                    return Eval::known(
                        entries
                            .iter()
                            .find(|(entry_key, _)| same_json(entry_key, key))
                            .map(|(_, value)| value.clone())
                            .unwrap_or(RuntimeValue::Undefined),
                    );
                }
                let Some(RuntimeValue::Object(object)) = Some(receiver) else {
                    return Eval::unknown();
                };
                if object.fields.len() != 1 {
                    return Eval::unknown();
                }
                let Some(RuntimeValue::String(input)) = object.fields.get("$duiUrlSearchParams")
                else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::String(key)) = Some(key) else {
                    return Eval::unknown();
                };
                match url_search_param(input, key) {
                    Some(Some(value)) => Eval::known(RuntimeValue::String(value)),
                    Some(None) => Eval::known(RuntimeValue::Null),
                    None => Eval::unknown(),
                }
            }
            "url.create" => {
                let Some(input) = values.first() else {
                    return Eval::unknown();
                };
                if values.len() > 2 {
                    return Eval::unknown();
                }
                url_create_pure(input, values.get(1))
                    .map(Eval::known)
                    .unwrap_or_else(Eval::unknown)
            }
            "urlSearchParams" => {
                let input = match values.first() {
                    None | Some(RuntimeValue::Undefined) => String::new(),
                    Some(RuntimeValue::String(input)) => input.clone(),
                    _ => return Eval::unknown(),
                };
                Eval::known(url_params_marker(input))
            }
            "urlSearchParams.get" => {
                let Some(RuntimeValue::Object(object)) = values.first() else {
                    return Eval::unknown();
                };
                if object.fields.len() != 1 {
                    return Eval::unknown();
                }
                let Some(RuntimeValue::String(input)) = object.fields.get("$duiUrlSearchParams")
                else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::String(key)) = values.get(1) else {
                    return Eval::unknown();
                };
                match url_search_param(input, key) {
                    Some(Some(value)) => Eval::known(RuntimeValue::String(value)),
                    Some(None) => Eval::known(RuntimeValue::Null),
                    None => Eval::unknown(),
                }
            }
            "findIndex" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::PureFunction(callback)) = values.get(1) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                for (index, item) in items.iter().enumerate() {
                    let mut nested = callback.scope.clone();
                    for (parameter_index, parameter) in callback.parameters.iter().enumerate() {
                        let argument = match parameter_index {
                            0 => Some(Eval::known(item.clone())),
                            1 => Some(Eval::known(RuntimeValue::Number(index as f64))),
                            2 => Some(Eval::known(RuntimeValue::Array(items.clone()))),
                            _ => None,
                        };
                        Self::bind_pure_parameter(&mut nested, parameter, argument);
                    }
                    let result = self.eval_expr(&callback.body, &nested, None, budget);
                    if !result.known {
                        return Eval::unknown();
                    }
                    if truthy(&result.value) {
                        return Eval::known(RuntimeValue::Number(index as f64));
                    }
                }
                Eval::known(RuntimeValue::Number(-1.0))
            }
            "find" | "map" | "filter" | "some" | "every" | "flatMap" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::PureFunction(callback)) = values.get(1) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut out = Vec::new();
                for (index, item) in items.iter().enumerate() {
                    let mut nested = callback.scope.clone();
                    for (parameter_index, parameter) in callback.parameters.iter().enumerate() {
                        let argument = match parameter_index {
                            0 => Some(Eval::known(item.clone())),
                            1 => Some(Eval::known(RuntimeValue::Number(index as f64))),
                            2 => Some(Eval::known(RuntimeValue::Array(items.clone()))),
                            _ => None,
                        };
                        Self::bind_pure_parameter(&mut nested, parameter, argument);
                    }
                    let result = self.eval_expr(&callback.body, &nested, None, budget);
                    if !result.known {
                        return Eval::unknown();
                    }
                    match name {
                        "find" if truthy(&result.value) => return Eval::known(item.clone()),
                        "some" if truthy(&result.value) => {
                            return Eval::known(RuntimeValue::Bool(true));
                        }
                        "every" if !truthy(&result.value) => {
                            return Eval::known(RuntimeValue::Bool(false));
                        }
                        "map" => out.push(result.value),
                        "flatMap" => match result.value {
                            RuntimeValue::Array(nested) => out.extend(nested),
                            RuntimeValue::LocalArray(nested) => out.extend(nested.borrow().clone()),
                            value => out.push(value),
                        },
                        "filter" if truthy(&result.value) => out.push(item.clone()),
                        _ => {}
                    }
                }
                match name {
                    "find" => Eval::known(RuntimeValue::Undefined),
                    "some" => Eval::known(RuntimeValue::Bool(false)),
                    "every" => Eval::known(RuntimeValue::Bool(true)),
                    _ => Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out)))),
                }
            }
            "reduce" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::PureFunction(callback)) = values.get(1) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut index = 0;
                let mut acc = if values.len() > 2 {
                    values[2].clone()
                } else {
                    let Some(first) = items.first() else {
                        return Eval::unknown();
                    };
                    index = 1;
                    first.clone()
                };
                while index < items.len() {
                    let item = &items[index];
                    let mut nested = callback.scope.clone();
                    for (parameter_index, parameter) in callback.parameters.iter().enumerate() {
                        let argument = match parameter_index {
                            0 => Some(Eval::known(acc.clone())),
                            1 => Some(Eval::known(item.clone())),
                            2 => Some(Eval::known(RuntimeValue::Number(index as f64))),
                            3 => Some(Eval::known(RuntimeValue::Array(items.clone()))),
                            _ => None,
                        };
                        Self::bind_pure_parameter(&mut nested, parameter, argument);
                    }
                    let result = self.eval_expr(&callback.body, &nested, None, budget);
                    if !result.known {
                        return Eval::unknown();
                    }
                    acc = result.value;
                    index += 1;
                }
                Eval::known(acc)
            }
            "sort" | "toSorted" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut out = items.clone();
                for index in 1..out.len() {
                    let mut cursor = index;
                    while cursor > 0 {
                        let ordering =
                            if let Some(RuntimeValue::PureFunction(callback)) = values.get(1) {
                                let mut nested = callback.scope.clone();
                                for (parameter_index, parameter) in
                                    callback.parameters.iter().enumerate()
                                {
                                    let argument = match parameter_index {
                                        0 => Some(Eval::known(out[cursor - 1].clone())),
                                        1 => Some(Eval::known(out[cursor].clone())),
                                        _ => None,
                                    };
                                    Self::bind_pure_parameter(&mut nested, parameter, argument);
                                }
                                let result = self.eval_expr(&callback.body, &nested, None, budget);
                                if !result.known {
                                    return Eval::unknown();
                                }
                                let Some(number) = runtime_number(&result.value) else {
                                    return Eval::unknown();
                                };
                                if number > 0.0 {
                                    std::cmp::Ordering::Greater
                                } else if number < 0.0 {
                                    std::cmp::Ordering::Less
                                } else {
                                    std::cmp::Ordering::Equal
                                }
                            } else {
                                let (Some(a), Some(b)) =
                                    (js_string(&out[cursor - 1]), js_string(&out[cursor]))
                                else {
                                    return Eval::unknown();
                                };
                                a.cmp(&b)
                            };
                        if ordering != std::cmp::Ordering::Greater {
                            break;
                        }
                        out.swap(cursor - 1, cursor);
                        cursor -= 1;
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            "includes" => match values.first() {
                Some(value) if array_items(value).is_some() => {
                    let items = array_items(value).unwrap_or_default();
                    let Some(expected) = values.get(1) else {
                        return Eval::unknown();
                    };
                    Eval::known(RuntimeValue::Bool(
                        items.iter().any(|item| same_json(item, expected)),
                    ))
                }
                Some(RuntimeValue::String(text)) => {
                    let Some(RuntimeValue::String(needle)) = values.get(1) else {
                        return Eval::unknown();
                    };
                    Eval::known(RuntimeValue::Bool(text.contains(needle)))
                }
                _ => Eval::unknown(),
            },
            "indexOf" => {
                let Some(RuntimeValue::String(input)) = values.first() else {
                    return Eval::unknown();
                };
                let Some(RuntimeValue::String(needle)) = values.get(1) else {
                    return Eval::unknown();
                };
                let position = match values.get(2).and_then(runtime_number) {
                    Some(value) if value.is_finite() => value as isize,
                    Some(_) => return Eval::unknown(),
                    None => 0,
                };
                Eval::known(RuntimeValue::Number(
                    string_index_of_utf16(input, needle, position) as f64,
                ))
            }
            "split" => {
                let Some(RuntimeValue::String(input)) = values.first() else {
                    return Eval::unknown();
                };
                let limit = match values.get(2).and_then(runtime_number) {
                    Some(value) if value.is_finite() && value >= 0.0 => Some(value as usize),
                    Some(_) => return Eval::unknown(),
                    None => None,
                };
                match values.get(1) {
                    Some(RuntimeValue::String(separator)) => {
                        string_split_utf16(input, separator, limit)
                            .map(|items| {
                                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(items))))
                            })
                            .unwrap_or_else(Eval::unknown)
                    }
                    Some(RuntimeValue::Object(object))
                        if matches!(
                            object.fields.get("$duiPureRegex"),
                            Some(RuntimeValue::Bool(true))
                        ) =>
                    {
                        let Some(RuntimeValue::String(pattern)) = object.fields.get("pattern")
                        else {
                            return Eval::unknown();
                        };
                        // Capturing groups are inserted into JavaScript split results, and
                        // empty matches have iterator positions that this subset does not model.
                        // Reject both rather than approximate. ASCII input makes the accepted
                        // escape classes agree between JavaScript and Rust regex semantics.
                        if !input.is_ascii() {
                            return Eval::unknown();
                        }
                        let Some(regex) = regex::Regex::new(pattern).ok() else {
                            return Eval::unknown();
                        };
                        if regex.captures_len() != 1 || regex.is_match("") {
                            return Eval::unknown();
                        }
                        let mut items: Vec<RuntimeValue> = regex
                            .split(input)
                            .map(|part| RuntimeValue::String(part.to_owned()))
                            .collect();
                        if let Some(limit) = limit {
                            items.truncate(limit);
                        }
                        Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(items))))
                    }
                    _ => Eval::unknown(),
                }
            }
            "at" => {
                let Some(RuntimeValue::Number(index)) = values.get(1) else {
                    return Eval::unknown();
                };
                if index.fract() != 0.0 {
                    return Eval::unknown();
                }
                match values.first().map(|value| (value, array_items(value))) {
                    Some((_, Some(items))) => {
                        let len = items.len() as isize;
                        let index = *index as isize;
                        let index = if index < 0 { len + index } else { index };
                        Eval::known(
                            items
                                .get(usize::try_from(index).unwrap_or(usize::MAX))
                                .cloned()
                                .unwrap_or(RuntimeValue::Undefined),
                        )
                    }
                    Some((RuntimeValue::String(text), _)) => {
                        let units: Vec<u16> = text.encode_utf16().collect();
                        let len = units.len() as isize;
                        let index = *index as isize;
                        let index = if index < 0 { len + index } else { index };
                        if index < 0 || index >= len {
                            Eval::known(RuntimeValue::Undefined)
                        } else {
                            String::from_utf16(&units[index as usize..index as usize + 1])
                                .ok()
                                .map(|value| Eval::known(RuntimeValue::String(value)))
                                .unwrap_or_else(Eval::unknown)
                        }
                    }
                    _ => Eval::unknown(),
                }
            }
            "json.stringify" => {
                let Some(value) = values.first() else {
                    return Eval::unknown();
                };
                match json_stringify_pure(value, false) {
                    Some(value) => Eval::known(RuntimeValue::String(value)),
                    None if matches!(value, RuntimeValue::Undefined) => {
                        Eval::known(RuntimeValue::Undefined)
                    }
                    None => Eval::unknown(),
                }
            }
            "join" => {
                let Some(items) = values.first().and_then(array_items) else {
                    return Eval::unknown();
                };
                let separator = match values.get(1) {
                    Some(RuntimeValue::String(value)) => value.clone(),
                    None => ",".into(),
                    _ => return Eval::unknown(),
                };
                let mut parts = Vec::new();
                for item in items {
                    if matches!(item, RuntimeValue::Null | RuntimeValue::Undefined) {
                        parts.push(String::new());
                    } else if let Some(value) = js_string(&item) {
                        parts.push(value);
                    } else {
                        return Eval::unknown();
                    }
                }
                Eval::known(RuntimeValue::String(parts.join(&separator)))
            }
            "slice" => {
                let start = match values.get(1) {
                    Some(RuntimeValue::Number(n)) if n.is_finite() => *n as isize,
                    None => 0,
                    _ => return Eval::unknown(),
                };
                let end = match values.get(2) {
                    Some(RuntimeValue::Number(n)) if n.is_finite() => Some(*n as isize),
                    None => None,
                    _ => return Eval::unknown(),
                };
                match values.first().map(|value| (value, array_items(value))) {
                    Some((_, Some(items))) => {
                        let len = items.len() as isize;
                        let clamp = |value: isize| {
                            if value < 0 {
                                (len + value).max(0)
                            } else {
                                value.min(len)
                            }
                        };
                        let start = clamp(start) as usize;
                        let end = clamp(end.unwrap_or(len)) as usize;
                        Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(
                            if end > start {
                                items[start..end].to_vec()
                            } else {
                                vec![]
                            },
                        ))))
                    }
                    Some((RuntimeValue::String(input), _)) => string_slice_utf16(input, start, end)
                        .map(|value| Eval::known(RuntimeValue::String(value)))
                        .unwrap_or_else(Eval::unknown),
                    _ => Eval::unknown(),
                }
            }
            "reverse" => values
                .first()
                .and_then(array_items)
                .map(|mut items| {
                    items.reverse();
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(items))))
                })
                .unwrap_or_else(Eval::unknown),
            "keys" => match values.first() {
                Some(value) if map_entries(value).is_some() => {
                    let entries = map_entries(value).unwrap_or_default();
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(
                        entries.into_iter().map(|(key, _)| key).collect(),
                    ))))
                }
                Some(RuntimeValue::Object(object))
                    if !object.fields.keys().any(|key| key.starts_with("$dui")) =>
                {
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(
                        object
                            .fields
                            .keys()
                            .cloned()
                            .map(RuntimeValue::String)
                            .collect(),
                    ))))
                }
                _ => Eval::unknown(),
            },
            "objectHas" => match (values.first(), values.get(1)) {
                (Some(RuntimeValue::Object(object)), Some(RuntimeValue::String(key)))
                    if !object.fields.keys().any(|field| field.starts_with("$dui")) =>
                {
                    if object.fields.contains_key(key) {
                        Eval::known(RuntimeValue::Bool(true))
                    } else if object.closed {
                        Eval::known(RuntimeValue::Bool(false))
                    } else {
                        Eval::unknown()
                    }
                }
                _ => Eval::unknown(),
            },
            "size" => match values.first() {
                Some(value) if map_entries(value).is_some() => Eval::known(RuntimeValue::Number(
                    map_entries(value).unwrap_or_default().len() as f64,
                )),
                Some(value) => array_items(value)
                    .map(|items| Eval::known(RuntimeValue::Number(items.len() as f64)))
                    .unwrap_or_else(Eval::unknown),
                None => Eval::unknown(),
            },
            _ => Eval::unknown(),
        }
    }

    fn new(model: &'a sm::SourceModel, options: &'a ExpandOptions) -> Self {
        Self {
            components: model
                .components
                .iter()
                .map(|component| (component.id.clone(), component))
                .collect(),
            slot_declarations: model
                .components
                .iter()
                .flat_map(|component| {
                    component
                        .slots
                        .iter()
                        .map(|slot| (slot.id.clone(), slot))
                        .collect::<Vec<_>>()
                })
                .collect(),
            edge_ids_by_from: model.edges.iter().fold(
                BTreeMap::new(),
                |mut grouped: BTreeMap<String, Vec<String>>, edge| {
                    grouped
                        .entry(edge.from.clone())
                        .or_default()
                        .push(edge.id.clone());
                    grouped
                },
            ),
            edge_targets_by_id: model
                .edges
                .iter()
                .filter_map(|edge| match &edge.to {
                    sm::EdgeTarget::Opaque { expr } => Some((edge.id.clone(), expr)),
                    sm::EdgeTarget::Screen { .. } | sm::EdgeTarget::Route { .. } => None,
                })
                .collect(),
            edge_target_values: BTreeMap::new(),
            values: &options.values,
            viewport_values: Vec::new(),
            dom_facts: BTreeMap::new(),
            dom_instance_source_ids: BTreeMap::new(),
            executed_document: model.executed_document.is_some(),
            next_dom_instance: 0,
            static_expansion: !options.settled_execution && model.executed_document.is_none(),
            selection: None,
            runtime_elements: 0,
            report: ExpandReport {
                component: options.component.clone(),
                ..ExpandReport::default()
            },
        }
    }

    fn program_scope(scope: &Scope, env: &ProgramEnv) -> Scope {
        let mut out = scope.clone();
        for frame in env {
            for (name, binding) in frame {
                out.bindings.insert(name.clone(), binding.value.clone());
            }
        }
        out
    }

    fn program_binding<'b>(env: &'b ProgramEnv, name: &str) -> Option<&'b ProgramBinding> {
        env.iter().rev().find_map(|frame| frame.get(name))
    }

    fn program_bind_pattern(
        env: &mut ProgramEnv,
        pattern: &sm::BindingPattern,
        value: RuntimeValue,
        mutable: bool,
    ) -> bool {
        let Some(frame) = env.last_mut() else {
            return false;
        };
        match pattern {
            sm::BindingPattern::Identifier { name } => {
                frame.insert(name.clone(), ProgramBinding { value, mutable });
            }
            sm::BindingPattern::Rest { name } => {
                if matches!(value, RuntimeValue::Array(_) | RuntimeValue::LocalArray(_)) {
                    frame.insert(name.clone(), ProgramBinding { value, mutable });
                }
            }
            sm::BindingPattern::Default { pattern, default } => {
                let value = if matches!(value, RuntimeValue::Undefined) {
                    let Some(default) = default else {
                        return false;
                    };
                    exact_json_runtime(default)
                } else {
                    value
                };
                return Self::program_bind_pattern(env, pattern, value, mutable);
            }
            sm::BindingPattern::Object {
                properties,
                rest,
                defaults,
                unsupported_defaults,
            } => {
                let RuntimeValue::Object(object) = &value else {
                    return false;
                };
                for (key, name) in properties {
                    let present = object
                        .fields
                        .get(key)
                        .cloned()
                        .or_else(|| object.closed.then_some(RuntimeValue::Undefined));
                    let value = match present {
                        Some(RuntimeValue::Undefined) | None => {
                            if unsupported_defaults.contains(key) {
                                return false;
                            }
                            defaults
                                .get(key)
                                .map(exact_json_runtime)
                                .or(present)
                                .unwrap_or(RuntimeValue::Unknown)
                        }
                        Some(value) => value,
                    };
                    if matches!(value, RuntimeValue::Unknown) {
                        return false;
                    }
                    frame.insert(name.clone(), ProgramBinding { value, mutable });
                }
                if let Some(rest) = rest {
                    let fields = object
                        .fields
                        .iter()
                        .filter(|(key, _)| !properties.contains_key(*key))
                        .map(|(key, value)| (key.clone(), value.clone()))
                        .collect();
                    frame.insert(
                        rest.clone(),
                        ProgramBinding {
                            value: RuntimeValue::Object(Rc::new(RuntimeObject {
                                excluded_keys: {
                                    let mut keys = object.excluded_keys.clone();
                                    keys.extend(properties.keys().cloned());
                                    keys
                                },
                                fields,
                                closed: object.closed,
                            })),
                            mutable,
                        },
                    );
                }
            }
            sm::BindingPattern::Array { items, rest } => {
                let Some(values) = array_items(&value) else {
                    return false;
                };
                for (index, name) in items.iter().enumerate() {
                    frame.insert(
                        name.clone(),
                        ProgramBinding {
                            value: values
                                .get(index)
                                .cloned()
                                .unwrap_or(RuntimeValue::Undefined),
                            mutable,
                        },
                    );
                }
                if let Some(rest) = rest {
                    frame.insert(
                        rest.clone(),
                        ProgramBinding {
                            value: RuntimeValue::LocalArray(Rc::new(RefCell::new(
                                values.iter().skip(items.len()).cloned().collect(),
                            ))),
                            mutable,
                        },
                    );
                }
            }
        }
        true
    }

    fn program_expression(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        env: &ProgramEnv,
        budget: &mut usize,
    ) -> Eval {
        // A direct binding preserves object identity. This is what lets `const copy = local`
        // share the same local collection while an input array stays an immutable input value.
        if let sm::Expr::Binding { name, path } = expr
            && path.is_empty()
            && let Some(binding) = Self::program_binding(env, name)
        {
            return Eval::known(binding.value.clone());
        }
        let inner = Self::program_scope(scope, env);
        self.eval_expr(expr, &inner, None, budget)
    }

    fn program_spend(budget: &mut usize) -> bool {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        true
    }

    fn program_statements(
        &mut self,
        statements: &[sm::ProgramStatement],
        scope: &Scope,
        env: &mut ProgramEnv,
        budget: &mut usize,
    ) -> ProgramFlow {
        for statement in statements {
            if !Self::program_spend(budget) {
                return ProgramFlow::Fail;
            }
            match statement {
                sm::ProgramStatement::Declare {
                    pattern,
                    value,
                    mutable,
                } => {
                    let value = if let Some(value) = value {
                        self.program_expression(value, scope, env, budget)
                    } else {
                        Eval::known(RuntimeValue::Undefined)
                    };
                    if !value.known
                        || !Self::program_bind_pattern(env, pattern, value.value, *mutable)
                    {
                        return ProgramFlow::Fail;
                    }
                }
                sm::ProgramStatement::Assign { name, value } => {
                    let value = self.program_expression(value, scope, env, budget);
                    if !value.known {
                        return ProgramFlow::Fail;
                    }
                    let Some(binding) = env.iter_mut().rev().find_map(|frame| frame.get_mut(name))
                    else {
                        return ProgramFlow::Fail;
                    };
                    if !binding.mutable {
                        return ProgramFlow::Fail;
                    }
                    binding.value = value.value;
                }
                sm::ProgramStatement::Evaluate { expression } => {
                    let value = self.program_expression(expression, scope, env, budget);
                    if !value.known {
                        return ProgramFlow::Fail;
                    }
                }
                sm::ProgramStatement::If {
                    condition,
                    consequent,
                    alternate,
                } => {
                    let condition = self.program_expression(condition, scope, env, budget);
                    if !condition.known {
                        return ProgramFlow::Fail;
                    }
                    env.push(BTreeMap::new());
                    let flow = self.program_statements(
                        if truthy(&condition.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        env,
                        budget,
                    );
                    env.pop();
                    if !matches!(flow, ProgramFlow::Normal) {
                        return flow;
                    }
                }
                sm::ProgramStatement::ForOf {
                    pattern,
                    source,
                    body,
                } => {
                    let source = self.program_expression(source, scope, env, budget);
                    if !source.known {
                        return ProgramFlow::Fail;
                    }
                    let snapshot = match &source.value {
                        RuntimeValue::Array(items) => Some(items.clone()),
                        _ => None,
                    };
                    let mut index = 0usize;
                    loop {
                        if !Self::program_spend(budget) || index > 16_384 {
                            return ProgramFlow::Fail;
                        }
                        let item = match &source.value {
                            RuntimeValue::LocalArray(items) => {
                                let items = items.borrow();
                                if index >= items.len() {
                                    break;
                                }
                                items[index].clone()
                            }
                            RuntimeValue::LocalMap(entries) => {
                                let entries = entries.borrow();
                                if index >= entries.len() {
                                    break;
                                }
                                let (key, value) = entries[index].clone();
                                RuntimeValue::LocalArray(Rc::new(RefCell::new(vec![key, value])))
                            }
                            RuntimeValue::Array(_) => {
                                let Some(items) = &snapshot else {
                                    return ProgramFlow::Fail;
                                };
                                if index >= items.len() {
                                    break;
                                }
                                items[index].clone()
                            }
                            _ => return ProgramFlow::Fail,
                        };
                        env.push(BTreeMap::new());
                        let bound = Self::program_bind_pattern(env, pattern, item, false);
                        let flow = if bound {
                            self.program_statements(body, scope, env, budget)
                        } else {
                            ProgramFlow::Fail
                        };
                        env.pop();
                        match flow {
                            ProgramFlow::Normal | ProgramFlow::Continue => {}
                            ProgramFlow::Break => break,
                            ProgramFlow::Return(_) | ProgramFlow::Fail => return flow,
                        }
                        index += 1;
                    }
                }
                sm::ProgramStatement::For {
                    init,
                    condition,
                    update,
                    body,
                } => {
                    env.push(BTreeMap::new());
                    let init_flow = self.program_statements(init, scope, env, budget);
                    if !matches!(init_flow, ProgramFlow::Normal) {
                        env.pop();
                        return ProgramFlow::Fail;
                    }
                    let mut iterations = 0usize;
                    let result = loop {
                        if !Self::program_spend(budget) || iterations >= 16_384 {
                            break ProgramFlow::Fail;
                        }
                        if let Some(condition) = condition {
                            let condition = self.program_expression(condition, scope, env, budget);
                            if !condition.known {
                                break ProgramFlow::Fail;
                            }
                            if !truthy(&condition.value) {
                                break ProgramFlow::Normal;
                            }
                        }
                        env.push(BTreeMap::new());
                        let body_flow = self.program_statements(body, scope, env, budget);
                        env.pop();
                        match body_flow {
                            ProgramFlow::Normal | ProgramFlow::Continue => {}
                            ProgramFlow::Break => break ProgramFlow::Normal,
                            ProgramFlow::Return(_) | ProgramFlow::Fail => break body_flow,
                        }
                        let update_flow = self.program_statements(update, scope, env, budget);
                        if !matches!(update_flow, ProgramFlow::Normal) {
                            break ProgramFlow::Fail;
                        }
                        iterations += 1;
                    };
                    env.pop();
                    if !matches!(result, ProgramFlow::Normal) {
                        return result;
                    }
                }
                sm::ProgramStatement::Continue => return ProgramFlow::Continue,
                sm::ProgramStatement::Break => return ProgramFlow::Break,
                sm::ProgramStatement::Return { value } => {
                    let value = if let Some(value) = value {
                        self.program_expression(value, scope, env, budget)
                    } else {
                        Eval::known(RuntimeValue::Undefined)
                    };
                    return if value.known {
                        ProgramFlow::Return(value.value)
                    } else {
                        ProgramFlow::Fail
                    };
                }
                sm::ProgramStatement::Push { target, values } => {
                    let target = self.program_expression(target, scope, env, budget);
                    if !target.known {
                        return ProgramFlow::Fail;
                    }
                    let RuntimeValue::LocalArray(items) = target.value else {
                        return ProgramFlow::Fail;
                    };
                    let mut pushed = Vec::with_capacity(values.len());
                    for value in values {
                        let value = self.program_expression(value, scope, env, budget);
                        if !value.known {
                            return ProgramFlow::Fail;
                        }
                        pushed.push(value.value);
                    }
                    let mut items = items.borrow_mut();
                    if items.len() + pushed.len() > 16_384 {
                        return ProgramFlow::Fail;
                    }
                    items.extend(pushed);
                }
                sm::ProgramStatement::SetAdd { target, value } => {
                    let target = self.program_expression(target, scope, env, budget);
                    let value = self.program_expression(value, scope, env, budget);
                    if !target.known || !value.known {
                        return ProgramFlow::Fail;
                    }
                    let RuntimeValue::LocalArray(items) = target.value else {
                        return ProgramFlow::Fail;
                    };
                    let mut items = items.borrow_mut();
                    if items.len() >= 16_384 {
                        return ProgramFlow::Fail;
                    }
                    if !items.iter().any(|item| same_json(item, &value.value)) {
                        items.push(value.value);
                    }
                }
                sm::ProgramStatement::MapSet { target, key, value } => {
                    let target = self.program_expression(target, scope, env, budget);
                    let key = self.program_expression(key, scope, env, budget);
                    let value = self.program_expression(value, scope, env, budget);
                    if !target.known || !key.known || !value.known {
                        return ProgramFlow::Fail;
                    }
                    let RuntimeValue::LocalMap(entries) = target.value else {
                        return ProgramFlow::Fail;
                    };
                    let mut entries = entries.borrow_mut();
                    if entries.len() >= 16_384
                        && !entries
                            .iter()
                            .any(|(entry, _)| same_json(entry, &key.value))
                    {
                        return ProgramFlow::Fail;
                    }
                    if let Some((_, existing)) = entries
                        .iter_mut()
                        .find(|(entry, _)| same_json(entry, &key.value))
                    {
                        *existing = value.value;
                    } else {
                        entries.push((key.value, value.value));
                    }
                }
            }
        }
        ProgramFlow::Normal
    }

    fn eval_program(
        &mut self,
        statements: &[sm::ProgramStatement],
        scope: &Scope,
        budget: &mut usize,
    ) -> Eval {
        let mut parameters = BTreeMap::new();
        for name in &scope.pure_parameters {
            if let Some(value) = scope.bindings.get(name) {
                parameters.insert(
                    name.clone(),
                    ProgramBinding {
                        value: value.clone(),
                        mutable: true,
                    },
                );
            }
        }
        let mut env = vec![parameters];
        match self.program_statements(statements, scope, &mut env, budget) {
            ProgramFlow::Return(value) => Eval::known(value),
            ProgramFlow::Normal => Eval::known(RuntimeValue::Undefined),
            _ => Eval::unknown(),
        }
    }

    fn length_px(value: &sm::Length, initial_font_size: f64) -> Option<f64> {
        match value.unit {
            sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(value.value),
            sm::LengthUnit::Rem | sm::LengthUnit::Em => Some(value.value * initial_font_size),
            _ => None,
        }
    }

    fn eval_expr(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        list_limit: Option<usize>,
        budget: &mut usize,
    ) -> Eval {
        if *budget == 0 {
            return Eval::unknown();
        }
        *budget -= 1;
        match expr {
            sm::Expr::ViewportMatches {
                min_width,
                max_width,
            } => {
                let Some(viewport) = scope.viewport else {
                    return Eval::unknown();
                };
                if let Some(min) = min_width {
                    let Some(px) = Self::length_px(min, viewport.initial_font_size) else {
                        return Eval::unknown();
                    };
                    if viewport.width < px {
                        return Eval::known(RuntimeValue::Bool(false));
                    }
                }
                if let Some(max) = max_width {
                    let Some(px) = Self::length_px(max, viewport.initial_font_size) else {
                        return Eval::unknown();
                    };
                    if viewport.width > px {
                        return Eval::known(RuntimeValue::Bool(false));
                    }
                }
                Eval::known(RuntimeValue::Bool(true))
            }
            sm::Expr::ViewportWidth => scope
                .viewport
                .map(|viewport| Eval::known(RuntimeValue::Number(viewport.width)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::ViewportHeight => scope
                .viewport
                .and_then(|viewport| viewport.height)
                .map(|height| Eval::known(RuntimeValue::Number(height)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::ViewportMedia { query } => scope
                .viewport
                .and_then(|viewport| media_query_matches(query, viewport))
                .map(|matches| Eval::known(RuntimeValue::Bool(matches)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::Environment { fact, resource } => match fact {
                sm::EnvironmentFact::Language => self
                    .values
                    .environment
                    .language
                    .as_ref()
                    .map(|language| Eval::known(RuntimeValue::String(language.clone())))
                    .unwrap_or_else(Eval::unknown),
                sm::EnvironmentFact::Languages => self
                    .values
                    .environment
                    .language
                    .as_ref()
                    .map(|language| {
                        Eval::known(RuntimeValue::Array(vec![RuntimeValue::String(
                            language.clone(),
                        )]))
                    })
                    .unwrap_or_else(Eval::unknown),
                sm::EnvironmentFact::ResourceAvailability => resource
                    .as_ref()
                    .and_then(|resource| self.values.environment.resources.get(resource))
                    .and_then(|availability| match availability {
                        ResourceAvailability::Loaded | ResourceAvailability::Failed => Some(
                            Eval::known(RuntimeValue::String(availability.as_str().to_owned())),
                        ),
                        ResourceAvailability::Unknown => None,
                    })
                    .unwrap_or_else(Eval::unknown),
            },
            sm::Expr::Literal { value } => Eval::known(exact_json_runtime(value)),
            sm::Expr::StaticAsset { sha256, .. } => self
                .values
                .assets
                .get(sha256)
                .map(|value| Eval::known(exact_json_runtime(value)))
                .unwrap_or_else(Eval::unknown),
            sm::Expr::RegistryClass { .. } => Eval::unknown(),
            sm::Expr::SelectRows {
                source,
                field,
                equals,
                first,
            } => {
                let rows = self.eval_expr(source, scope, None, budget);
                if !rows.known {
                    return rows;
                }
                let Some(rows) = array_items(&rows.value) else {
                    return Eval::unknown();
                };
                if rows.len() > 2048 {
                    return Eval::unknown();
                }
                let expected = self.eval_expr(equals, scope, None, budget);
                if !expected.known || !is_scalar(&expected.value) {
                    return Eval::unknown();
                }
                let mut matches = Vec::new();
                for row in &rows {
                    let actual = lookup_path(row, std::slice::from_ref(field));
                    if !actual.known || !is_scalar(&actual.value) {
                        return Eval::unknown();
                    }
                    if !scalar_strict_equal(&actual.value, &expected.value) {
                        continue;
                    }
                    if *first {
                        return Eval::known(row.clone());
                    }
                    matches.push(row.clone());
                }
                if *first {
                    Eval::known(RuntimeValue::Undefined)
                } else {
                    Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(matches))))
                }
            }
            sm::Expr::MapPairs { source } => {
                let source = self.eval_expr(source, scope, None, budget);
                if !source.known {
                    return source;
                }
                let Some(items) = array_items(&source.value) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut pairs: Vec<(String, RuntimeValue)> = Vec::new();
                for entry in items {
                    let Some(pair) = array_items(&entry) else {
                        return Eval::unknown();
                    };
                    if pair.len() != 2 {
                        return Eval::unknown();
                    }
                    let RuntimeValue::String(key) = &pair[0] else {
                        return Eval::unknown();
                    };
                    if let Some((_, value)) = pairs.iter_mut().find(|(pair_key, _)| pair_key == key)
                    {
                        *value = pair[1].clone();
                    } else {
                        pairs.push((key.clone(), pair[1].clone()));
                    }
                }
                Eval::known(RuntimeValue::Array(
                    pairs
                        .into_iter()
                        .map(|(key, value)| {
                            RuntimeValue::Array(vec![RuntimeValue::String(key), value])
                        })
                        .collect(),
                ))
            }
            sm::Expr::Project {
                source,
                parameter,
                body,
            } => {
                let source = self.eval_expr(source, scope, None, budget);
                if !source.known {
                    return source;
                }
                let Some(items) = array_items(&source.value) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let mut inner = scope.clone();
                    inner.bindings.insert(parameter.clone(), item.clone());
                    let result = self.eval_expr(body, &inner, None, budget);
                    if !result.known {
                        return result;
                    }
                    out.push(result.value);
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            sm::Expr::Entries { source } => {
                let source = self.eval_expr(source, scope, None, budget);
                if !source.known {
                    return source;
                }
                let Some(items) = array_items(&source.value) else {
                    return Eval::unknown();
                };
                if items.len() > 2048 {
                    return Eval::unknown();
                }
                let mut fields = BTreeMap::new();
                for entry in items {
                    let Some(pair) = array_items(&entry) else {
                        return Eval::unknown();
                    };
                    if pair.len() != 2 {
                        return Eval::unknown();
                    }
                    let RuntimeValue::String(key) = &pair[0] else {
                        return Eval::unknown();
                    };
                    fields.insert(key.clone(), pair[1].clone());
                }
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields,
                    closed: false,
                })))
            }
            sm::Expr::Program { statements } => self.eval_program(statements, scope, budget),
            sm::Expr::Function { parameters, body } => {
                Eval::known(RuntimeValue::PureFunction(Rc::new(PureFunction {
                    parameters: parameters.clone(),
                    body: (**body).clone(),
                    scope: scope.clone(),
                })))
            }
            sm::Expr::Call { callee, arguments } => {
                if scope.pure_depth >= 24 {
                    return Eval::unknown();
                }
                let callee = self.eval_expr(callee, scope, None, budget);
                if !callee.known {
                    return callee;
                }
                let RuntimeValue::PureFunction(function) = callee.value else {
                    return Eval::unknown();
                };
                let mut nested = function.scope.clone();
                nested.contexts = scope.contexts.clone();
                nested.viewport = scope.viewport.or(nested.viewport);
                nested.pure_depth = scope.pure_depth + 1;
                let mut flattened: Vec<Option<Eval>> = Vec::new();
                for argument in arguments {
                    let value = self.eval_expr(argument, scope, None, budget);
                    if value.known
                        && let RuntimeValue::Object(object) = &value.value
                        && object.fields.len() == 1
                        && let Some(RuntimeValue::Array(items)) =
                            object.fields.get("$duiPureSpread")
                    {
                        flattened.extend(items.iter().cloned().map(|item| Some(Eval::known(item))));
                    } else {
                        flattened.push(Some(value));
                    }
                }
                let arguments = flattened;
                Self::bind_pure_parameters(&mut nested, &function.parameters, &arguments);
                self.eval_expr(&function.body, &nested, None, budget)
            }
            sm::Expr::Builtin { name, arguments } => {
                let values: Vec<_> = arguments
                    .iter()
                    .map(|argument| self.eval_expr(argument, scope, None, budget))
                    .collect();
                if values.iter().any(|value| !value.known) {
                    return Eval::unknown();
                }
                self.eval_builtin(
                    name,
                    values.into_iter().map(|value| value.value).collect(),
                    budget,
                )
            }
            sm::Expr::Template { node } => {
                if let Some(function) = function_content_from_node(node, scope) {
                    Eval::known(RuntimeValue::FunctionContent(Rc::new(function)))
                } else {
                    Eval::unknown()
                }
            }
            sm::Expr::NodeValue { node } => {
                Eval::known(RuntimeValue::NodeContent(Rc::new(NodeContent {
                    nodes: vec![(**node).clone()],
                    scope: scope.clone(),
                    declaration_stack: scope.stack.clone(),
                    route_outlet: None,
                })))
            }
            sm::Expr::Array { items } => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let value = self.eval_expr(item, scope, None, budget);
                    if !value.known {
                        return value;
                    }
                    if let RuntimeValue::Object(object) = &value.value
                        && object.fields.len() == 1
                        && let Some(RuntimeValue::Array(items)) =
                            object.fields.get("$duiPureSpread")
                    {
                        out.extend(items.iter().cloned());
                    } else {
                        out.push(value.value);
                    }
                }
                Eval::known(RuntimeValue::LocalArray(Rc::new(RefCell::new(out))))
            }
            sm::Expr::Context {
                context,
                path,
                default,
            } => {
                let value = scope
                    .contexts
                    .as_ref()
                    .and_then(|contexts| contexts.get(context));
                let Some(value) = value else {
                    let Some(default) = default else {
                        return Eval::unknown();
                    };
                    let fallback = self.eval_expr(default, scope, None, budget);
                    if !fallback.known {
                        return Eval::unknown();
                    };
                    return lookup_path(&fallback.value, path);
                };
                if !value.known {
                    return Eval::unknown();
                }
                lookup_path(&value.value, path)
            }
            sm::Expr::Record { base, fields } => {
                let mut object = BTreeMap::new();
                let mut closed = true;
                let mut base_object = None;
                if let Some(base) = base {
                    let base = self.eval_expr(base, scope, None, budget);
                    if base.known {
                        match &base.value {
                            RuntimeValue::Object(base_value) => {
                                closed = base_value.closed;
                                object.extend(base_value.fields.clone());
                                base_object = Some(base_value.clone());
                            }
                            RuntimeValue::Null
                            | RuntimeValue::Undefined
                            | RuntimeValue::Bool(_)
                            | RuntimeValue::Number(_) => {}
                            _ => closed = false,
                        }
                    } else {
                        closed = false;
                    }
                }
                for (key, field) in fields {
                    let result = self.eval_expr(field, scope, None, budget);
                    object.insert(
                        key.clone(),
                        if result.known {
                            result.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
                let excluded_keys = merged_excluded_keys(base_object.iter(), &object, closed);
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys,
                    fields: object,
                    closed,
                })))
            }
            sm::Expr::Slot { slot, path } => {
                let Some(value) = scope.slots.get(slot) else {
                    return Eval::unknown();
                };
                if let Some(table) = self.table_lookup(value, path, list_limit) {
                    return table;
                }
                lookup_path(value, path)
            }
            sm::Expr::Item { list, path } => {
                let Some(value) = scope.items.get(list) else {
                    return Eval::unknown();
                };
                lookup_path(value, path)
            }
            sm::Expr::Binding { name, path } => {
                let Some(value) = scope.bindings.get(name) else {
                    return Eval::unknown();
                };
                lookup_path(value, path)
            }
            sm::Expr::Undefined => Eval::known(RuntimeValue::Undefined),
            sm::Expr::Opaque { text, .. } => {
                if let Some(value) = scope.expressions.get(text) {
                    Eval::known(input_json_runtime(
                        value,
                        self.values.exact_expressions.get(text),
                        false,
                    ))
                } else {
                    Eval::unknown()
                }
            }
            sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
                let object_value = self.eval_expr(object, scope, None, budget);
                if !object_value.known {
                    return Eval::unknown();
                }
                if matches!(expr, sm::Expr::OptionalIndex { .. })
                    && matches!(
                        object_value.value,
                        RuntimeValue::Null | RuntimeValue::Undefined
                    )
                {
                    return Eval::known(RuntimeValue::Undefined);
                }
                let key_value = self.eval_expr(key, scope, None, budget);
                if !key_value.known {
                    return Eval::unknown();
                }
                let Some(key) = runtime_string(&key_value.value) else {
                    return Eval::unknown();
                };
                if !is_object(&object_value.value)
                    && !matches!(
                        object_value.value,
                        RuntimeValue::Array(_)
                            | RuntimeValue::LocalArray(_)
                            | RuntimeValue::LocalMap(_)
                            | RuntimeValue::String(_)
                    )
                {
                    return Eval::unknown();
                }
                let exists = match &object_value.value {
                    RuntimeValue::Object(object) => object.fields.contains_key(&key),
                    RuntimeValue::Array(items) => {
                        key.parse::<usize>().ok().is_some_and(|i| i < items.len())
                            || key == "length"
                    }
                    RuntimeValue::LocalArray(items) => {
                        let items = items.borrow();
                        key.parse::<usize>().ok().is_some_and(|i| i < items.len())
                            || key == "length"
                            || key == "size"
                    }
                    RuntimeValue::LocalMap(_) => key == "size",
                    RuntimeValue::String(_) => key == "length",
                    _ => false,
                };
                if !exists {
                    let missing_is_undefined = match &object_value.value {
                        RuntimeValue::Object(object) => object.closed,
                        RuntimeValue::Array(_) | RuntimeValue::LocalArray(_) => {
                            key.parse::<usize>().is_ok()
                        }
                        _ => false,
                    };
                    if !missing_is_undefined {
                        return Eval::unknown();
                    }
                }
                lookup_path(&object_value.value, &[key])
            }
            sm::Expr::Object { properties } => {
                let mut fields = BTreeMap::new();
                for (key, property) in properties {
                    let value = self.eval_expr(property, scope, None, budget);
                    fields.insert(
                        key.clone(),
                        if value.known {
                            value.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
                let closed = !fields.contains_key("$duiTable");
                Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields,
                    closed,
                })))
            }
            sm::Expr::Unary { operator, value } => {
                if !matches!(operator.as_str(), "!" | "-" | "typeof") {
                    return Eval::unknown();
                }
                let value = self.eval_expr(value, scope, None, budget);
                if !value.known {
                    return value;
                }
                match operator.as_str() {
                    "!" => Eval::known(RuntimeValue::Bool(!truthy(&value.value))),
                    "typeof" => Eval::known(RuntimeValue::String(type_of(&value.value).into())),
                    "-" => runtime_number(&value.value)
                        .map(|number| Eval::known(RuntimeValue::Number(-number)))
                        .unwrap_or_else(Eval::unknown),
                    _ => Eval::unknown(),
                }
            }
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.eval_expr(condition, scope, None, budget);
                if condition.known {
                    return self.eval_expr(
                        if truthy(&condition.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        None,
                        budget,
                    );
                }
                let consequent = self.eval_expr(consequent, scope, None, budget);
                let alternate = self.eval_expr(alternate, scope, None, budget);
                if consequent.known
                    && alternate.known
                    && is_scalar(&consequent.value)
                    && same_json(&consequent.value, &alternate.value)
                {
                    return consequent;
                }
                Eval::unknown()
            }
            sm::Expr::Binary {
                operator,
                left,
                right,
            } => {
                let left_value = self.eval_expr(left, scope, None, budget);
                if operator == "&&" {
                    if left_value.known && !truthy(&left_value.value) {
                        return left_value;
                    }
                    let right_value = self.eval_expr(right, scope, None, budget);
                    if !left_value.known && right_value.known && !truthy(&right_value.value) {
                        return Eval::known(RuntimeValue::Bool(false));
                    }
                    return if left_value.known {
                        right_value
                    } else {
                        Eval::unknown()
                    };
                }
                if operator == "||" {
                    if left_value.known && truthy(&left_value.value) {
                        return left_value;
                    }
                    let right_value = self.eval_expr(right, scope, None, budget);
                    if !left_value.known && right_value.known && truthy(&right_value.value) {
                        return Eval::known(RuntimeValue::Bool(true));
                    }
                    return if left_value.known {
                        right_value
                    } else {
                        Eval::unknown()
                    };
                }
                if !left_value.known {
                    return Eval::unknown();
                }
                if operator == "??" {
                    if !matches!(
                        left_value.value,
                        RuntimeValue::Null | RuntimeValue::Undefined
                    ) {
                        return left_value;
                    }
                    return self.eval_expr(right, scope, None, budget);
                }
                let right_value = self.eval_expr(right, scope, None, budget);
                if !right_value.known {
                    return Eval::unknown();
                }
                match operator.as_str() {
                    "in" => {
                        let Some(key) = runtime_string(&left_value.value) else {
                            return Eval::unknown();
                        };
                        match &right_value.value {
                            RuntimeValue::Object(object) => {
                                if object.fields.contains_key(&key) {
                                    Eval::known(RuntimeValue::Bool(true))
                                } else if object.closed {
                                    Eval::known(RuntimeValue::Bool(false))
                                } else {
                                    Eval::unknown()
                                }
                            }
                            _ => Eval::unknown(),
                        }
                    }
                    "+" => {
                        let primitive = |value: &RuntimeValue| {
                            matches!(
                                value,
                                RuntimeValue::Null
                                    | RuntimeValue::Undefined
                                    | RuntimeValue::String(_)
                                    | RuntimeValue::Number(_)
                                    | RuntimeValue::Bool(_)
                            )
                        };
                        let string_left = matches!(left_value.value, RuntimeValue::String(_));
                        let string_right = matches!(right_value.value, RuntimeValue::String(_));
                        if string_left || string_right {
                            if primitive(&left_value.value) && primitive(&right_value.value) {
                                let text = |value: &RuntimeValue| match value {
                                    RuntimeValue::Null => "null".to_owned(),
                                    RuntimeValue::Undefined => "undefined".to_owned(),
                                    RuntimeValue::String(value) => value.clone(),
                                    RuntimeValue::Number(value) => {
                                        runtime_string(&RuntimeValue::Number(*value))
                                            .unwrap_or_default()
                                    }
                                    RuntimeValue::Bool(value) => value.to_string(),
                                    _ => String::new(),
                                };
                                Eval::known(RuntimeValue::String(format!(
                                    "{}{}",
                                    text(&left_value.value),
                                    text(&right_value.value)
                                )))
                            } else {
                                Eval::unknown()
                            }
                        } else if let (Some(a), Some(b)) = (
                            runtime_number(&left_value.value),
                            runtime_number(&right_value.value),
                        ) {
                            Eval::known(RuntimeValue::Number(a + b))
                        } else {
                            Eval::unknown()
                        }
                    }
                    "-" | "*" | "/" | "%" => {
                        let (Some(a), Some(b)) = (
                            runtime_number(&left_value.value),
                            runtime_number(&right_value.value),
                        ) else {
                            return Eval::unknown();
                        };
                        if !a.is_finite() || !b.is_finite() {
                            return Eval::unknown();
                        }
                        let value = match operator.as_str() {
                            "-" => a - b,
                            "*" => a * b,
                            "/" if b != 0.0 => a / b,
                            "%" if b != 0.0 => a % b,
                            _ => return Eval::unknown(),
                        };
                        if value.is_finite() {
                            Eval::known(RuntimeValue::Number(value))
                        } else {
                            Eval::unknown()
                        }
                    }
                    "===" => Eval::known(RuntimeValue::Bool(same_json(
                        &left_value.value,
                        &right_value.value,
                    ))),
                    "!==" => Eval::known(RuntimeValue::Bool(!same_json(
                        &left_value.value,
                        &right_value.value,
                    ))),
                    "==" | "!=" => {
                        let nullish = |value: &RuntimeValue| {
                            matches!(value, RuntimeValue::Null | RuntimeValue::Undefined)
                        };
                        let equal = if nullish(&left_value.value) || nullish(&right_value.value) {
                            nullish(&left_value.value) && nullish(&right_value.value)
                        } else if is_scalar(&left_value.value)
                            && is_scalar(&right_value.value)
                            && std::mem::discriminant(&left_value.value)
                                == std::mem::discriminant(&right_value.value)
                        {
                            same_json(&left_value.value, &right_value.value)
                        } else {
                            return Eval::unknown();
                        };
                        Eval::known(RuntimeValue::Bool(if operator == "==" {
                            equal
                        } else {
                            !equal
                        }))
                    }
                    ">" | ">=" | "<" | "<=" => {
                        let value = if let (RuntimeValue::String(a), RuntimeValue::String(b)) =
                            (&left_value.value, &right_value.value)
                        {
                            let a = a.encode_utf16().collect::<Vec<_>>();
                            let b = b.encode_utf16().collect::<Vec<_>>();
                            match operator.as_str() {
                                ">" => a > b,
                                ">=" => a >= b,
                                "<" => a < b,
                                _ => a <= b,
                            }
                        } else {
                            let (Some(a), Some(b)) =
                                (js_number(&left_value.value), js_number(&right_value.value))
                            else {
                                return Eval::unknown();
                            };
                            if a.is_nan() || b.is_nan() {
                                false
                            } else {
                                match operator.as_str() {
                                    ">" => a > b,
                                    ">=" => a >= b,
                                    "<" => a < b,
                                    _ => a <= b,
                                }
                            }
                        };
                        Eval::known(RuntimeValue::Bool(value))
                    }
                    _ => Eval::unknown(),
                }
            }
        }
    }

    fn table_runtime(&self, value: &RuntimeValue) -> Option<TableRuntime> {
        let RuntimeValue::Object(source) = value else {
            return None;
        };
        if !matches!(source.fields.get("$duiTable"), Some(RuntimeValue::Number(v)) if *v == 1.0) {
            return None;
        }
        let Some(RuntimeValue::Array(data)) = source.fields.get("data") else {
            return None;
        };
        let Some(RuntimeValue::Array(columns_value)) = source.fields.get("columns") else {
            return None;
        };
        let mut columns = Vec::new();
        for column in columns_value {
            let RuntimeValue::Object(column_object) = column else {
                continue;
            };
            if matches!(
                column_object.fields.get("id"),
                Some(RuntimeValue::String(_))
            ) {
                columns.push(column.clone());
            }
        }
        let state = source
            .fields
            .get("state")
            .cloned()
            .unwrap_or(RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: BTreeMap::new(),
                closed: false,
            })));
        let visibility = object_get(&state, "columnVisibility").cloned();
        let visible_columns: Vec<_> = columns
            .iter()
            .filter(|column| {
                let Some(RuntimeValue::String(id)) = object_get(column, "id") else {
                    return false;
                };
                !matches!(
                    object_get(&visibility.clone().unwrap_or(RuntimeValue::Null), id),
                    Some(RuntimeValue::Bool(false))
                )
            })
            .cloned()
            .collect();
        let accessor = |row: &RuntimeValue, column: &RuntimeValue| -> RuntimeValue {
            let key = object_get(column, "accessorKey")
                .and_then(runtime_string)
                .or_else(|| object_get(column, "id").and_then(runtime_string));
            let Some(key) = key else {
                return RuntimeValue::Undefined;
            };
            object_get(row, &key)
                .cloned()
                .unwrap_or(RuntimeValue::Undefined)
        };
        let mut rows = data.clone();
        if let Some(RuntimeValue::Array(sorting)) = object_get(&state, "sorting") {
            for sort in sorting.iter().rev() {
                let Some(RuntimeValue::String(id)) = object_get(sort, "id") else {
                    continue;
                };
                let direction =
                    if matches!(object_get(sort, "desc"), Some(RuntimeValue::Bool(true))) {
                        -1.0
                    } else {
                        1.0
                    };
                let Some(column) = columns.iter().find(|column| matches!(object_get(column, "id"), Some(RuntimeValue::String(found)) if found == id)) else {
                    continue;
                };
                rows.sort_by(|a, b| {
                    let av = accessor(a, column);
                    let bv = accessor(b, column);
                    let order = match (&av, &bv) {
                        (RuntimeValue::Number(a), RuntimeValue::Number(b)) => {
                            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
                        }
                        (RuntimeValue::String(a), RuntimeValue::String(b)) => a.cmp(b),
                        _ => std::cmp::Ordering::Equal,
                    };
                    if direction < 0.0 {
                        order.reverse()
                    } else {
                        order
                    }
                });
            }
        }
        let pagination = object_get(&state, "pagination")
            .cloned()
            .unwrap_or(RuntimeValue::Null);
        let page_size = object_get(&pagination, "pageSize")
            .and_then(runtime_number)
            .filter(|v| *v > 0.0)
            .map(|v| v.floor() as usize)
            .unwrap_or(rows.len().max(1));
        let page_count = rows.len().div_ceil(page_size).max(1);
        let page_index = object_get(&pagination, "pageIndex")
            .and_then(runtime_number)
            .map(|v| v.floor() as isize)
            .unwrap_or(0)
            .clamp(0, page_count as isize - 1) as usize;
        let start = page_index * page_size;
        let count = page_size.min(rows.len().saturating_sub(start));
        let row_id_path = source
            .fields
            .get("rowIdPath")
            .and_then(|value| match value {
                RuntimeValue::Array(items) => Some(
                    items
                        .iter()
                        .filter_map(|item| match item {
                            RuntimeValue::String(item) => Some(item.clone()),
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .unwrap_or_default();
        let column_context = |column: &RuntimeValue| {
            let mut fields = BTreeMap::new();
            if let Some(id) = object_get(column, "id") {
                fields.insert("id".to_owned(), id.clone());
            }
            fields.insert("columnDef".to_owned(), column.clone());
            let can_sort = !matches!(
                object_get(column, "enableSorting"),
                Some(RuntimeValue::Bool(false))
            ) && object_get(column, "accessorKey").is_some();
            fields.insert("canSort".to_owned(), RuntimeValue::Bool(can_sort));
            RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields,
                closed: false,
            }))
        };
        let mut materialized = Vec::new();
        for index in 0..count {
            let original = rows
                .get(start + index)
                .cloned()
                .unwrap_or(RuntimeValue::Undefined);
            let mut keyed = original.clone();
            for key in &row_id_path {
                keyed = object_get(&keyed, key)
                    .cloned()
                    .unwrap_or(RuntimeValue::Undefined);
            }
            let id = runtime_string(&keyed).unwrap_or_else(|| index.to_string());
            let mut values = BTreeMap::new();
            for column in &columns {
                if object_get(column, "accessorKey").is_some()
                    && let Some(RuntimeValue::String(column_id)) = object_get(column, "id")
                {
                    values.insert(column_id.clone(), accessor(&original, column));
                }
            }
            let row_object = RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: [
                    ("id".to_owned(), RuntimeValue::String(id.clone())),
                    ("index".to_owned(), RuntimeValue::Number(index as f64)),
                    ("original".to_owned(), original.clone()),
                    (
                        "values".to_owned(),
                        RuntimeValue::Object(Rc::new(RuntimeObject {
                            excluded_keys: BTreeSet::new(),
                            fields: values,
                            closed: false,
                        })),
                    ),
                ]
                .into_iter()
                .collect(),
                closed: false,
            }));
            let mut visible_cells = Vec::new();
            for column in &visible_columns {
                let Some(RuntimeValue::String(column_id)) = object_get(column, "id") else {
                    continue;
                };
                let mut cell = BTreeMap::new();
                cell.insert(
                    "id".to_owned(),
                    RuntimeValue::String(format!("{id}_{column_id}")),
                );
                cell.insert("column".to_owned(), column_context(column));
                cell.insert(
                    "columnId".to_owned(),
                    RuntimeValue::String(column_id.clone()),
                );
                cell.insert("row".to_owned(), row_object.clone());
                cell.insert("rowId".to_owned(), RuntimeValue::String(id.clone()));
                if let Some(node) = object_get(column, "cellNode") {
                    cell.insert("cellNode".to_owned(), node.clone());
                }
                visible_cells.push(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields: cell,
                    closed: false,
                })));
            }
            let mut row = BTreeMap::new();
            row.insert("id".to_owned(), RuntimeValue::String(id));
            row.insert("index".to_owned(), RuntimeValue::Number(index as f64));
            row.insert("original".to_owned(), original);
            row.insert(
                "visibleCells".to_owned(),
                RuntimeValue::Array(visible_cells),
            );
            materialized.push(RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: row,
                closed: false,
            })));
        }
        let headers: Vec<_> = visible_columns
            .iter()
            .filter_map(|column| {
                let RuntimeValue::String(column_id) = object_get(column, "id")? else {
                    return None;
                };
                let mut header = BTreeMap::new();
                header.insert("id".to_owned(), RuntimeValue::String(column_id.clone()));
                header.insert("column".to_owned(), column_context(column));
                header.insert(
                    "columnId".to_owned(),
                    RuntimeValue::String(column_id.clone()),
                );
                header.insert("isPlaceholder".to_owned(), RuntimeValue::Bool(false));
                if let Some(node) = object_get(column, "headerNode") {
                    header.insert("headerNode".to_owned(), node.clone());
                }
                Some(RuntimeValue::Object(Rc::new(RuntimeObject {
                    excluded_keys: BTreeSet::new(),
                    fields: header,
                    closed: false,
                })))
            })
            .collect();
        let header_group = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: [
                ("id".to_owned(), RuntimeValue::String("0".to_owned())),
                ("headers".to_owned(), RuntimeValue::Array(headers)),
            ]
            .into_iter()
            .collect(),
            closed: false,
        }));
        let metadata = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys: BTreeSet::new(),
            fields: [
                (
                    "headerGroups".to_owned(),
                    RuntimeValue::Array(vec![header_group]),
                ),
                (
                    "pageCount".to_owned(),
                    RuntimeValue::Number(page_count as f64),
                ),
                (
                    "canPreviousPage".to_owned(),
                    RuntimeValue::Bool(page_index > 0),
                ),
                (
                    "canNextPage".to_owned(),
                    RuntimeValue::Bool(page_index + 1 < page_count),
                ),
                ("columns".to_owned(), RuntimeValue::Array(columns)),
                (
                    "visibleColumns".to_owned(),
                    RuntimeValue::Array(visible_columns.iter().map(column_context).collect()),
                ),
                ("state".to_owned(), state),
            ]
            .into_iter()
            .collect(),
            closed: false,
        }));
        Some(TableRuntime {
            count,
            rows: materialized,
            metadata,
        })
    }

    fn table_lookup(
        &self,
        value: &RuntimeValue,
        path: &[String],
        limit: Option<usize>,
    ) -> Option<Eval> {
        if path.is_empty() {
            return None;
        }
        let runtime = self.table_runtime(value)?;
        if path[0] == "rowModel" && path.get(1).is_some_and(|part| part == "rows") {
            if path.len() == 2 {
                let count = limit.unwrap_or(runtime.count).min(runtime.count);
                return Some(Eval::known(RuntimeValue::Array(
                    runtime.rows.iter().take(count).cloned().collect(),
                )));
            }
            if path[2] == "length" {
                return Some(lookup_path(
                    &RuntimeValue::Number(runtime.count as f64),
                    &path[3..],
                ));
            }
            let Ok(index) = path[2].parse::<usize>() else {
                return Some(Eval::unknown());
            };
            if index >= runtime.count {
                return Some(Eval::unknown());
            }
            return runtime
                .rows
                .get(index)
                .map(|row| lookup_path(row, &path[3..]));
        }
        if path[0] == "rowModel" && path.len() == 1 {
            return Some(Eval::known(RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields: [("rows".to_owned(), RuntimeValue::Array(runtime.rows.clone()))]
                    .into_iter()
                    .collect(),
                closed: false,
            }))));
        }
        object_get(&runtime.metadata, &path[0])?;
        Some(lookup_path(&runtime.metadata, path))
    }

    fn unresolved_spread_fields(
        &mut self,
        expr: &sm::Expr,
        scope: &Scope,
        budget: &mut usize,
    ) -> Option<BTreeMap<String, Eval>> {
        match expr {
            sm::Expr::Object { properties } => Some(
                properties
                    .iter()
                    .map(|(key, property)| {
                        (key.clone(), self.eval_expr(property, scope, None, budget))
                    })
                    .collect(),
            ),
            sm::Expr::Literal { value } => {
                let Value::Object(fields) = value else {
                    return None;
                };
                Some(
                    fields
                        .iter()
                        .map(|(key, value)| (key.clone(), Eval::known(exact_json_runtime(value))))
                        .collect(),
                )
            }
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let condition = self.eval_expr(condition, scope, None, budget);
                if condition.known {
                    return self.unresolved_spread_fields(
                        if truthy(&condition.value) {
                            consequent
                        } else {
                            alternate
                        },
                        scope,
                        budget,
                    );
                }
                let consequent = self.unresolved_spread_fields(consequent, scope, budget)?;
                let alternate = self.unresolved_spread_fields(alternate, scope, budget)?;
                let mut merged = BTreeMap::new();
                let keys: BTreeSet<String> =
                    consequent.keys().chain(alternate.keys()).cloned().collect();
                for key in keys {
                    let left = consequent.get(&key);
                    let right = alternate.get(&key);
                    let matched = match (left, right) {
                        (Some(left), Some(right)) if left.known && right.known => {
                            same_json(&left.value, &right.value)
                        }
                        _ => false,
                    };
                    merged.insert(
                        key,
                        if matched {
                            left.cloned().unwrap_or_else(Eval::unknown)
                        } else {
                            Eval::unknown()
                        },
                    );
                }
                Some(merged)
            }
            _ => None,
        }
    }

    fn slot_declaration_detail(slot: &sm::Slot) -> String {
        let kind = match slot.kind {
            sm::SlotKind::Prop => "prop",
            sm::SlotKind::Local => "local state",
            sm::SlotKind::Store => "store value",
            sm::SlotKind::Context => "context value",
            sm::SlotKind::Route => "route value",
            sm::SlotKind::Query => "query value",
            sm::SlotKind::External => "external value",
        };
        if let Some(source) = &slot.source {
            return format!(
                "{kind} {} reads {}, which is not proven",
                slot.name,
                source_excerpt(source, 84)
            );
        }
        if let Some(initial) = &slot.initial {
            return format!(
                "{kind} {} has no proven input and its default {} is not proven",
                slot.name,
                expr_label(initial)
            );
        }
        format!(
            "{kind} {} has no proven value in the selected state",
            slot.name
        )
    }

    fn unproven_detail(&mut self, expr: &sm::Expr, scope: &Scope, depth: usize) -> String {
        if depth >= 5 {
            return "the expression is too deep to explain deterministically".to_owned();
        }
        match expr {
            sm::Expr::Slot { slot, path } => {
                if let Some(detail) = scope.unproven_slots.get(slot) {
                    return detail.clone();
                }
                let declaration = self.slot_declarations.get(slot).copied();
                match scope.slots.get(slot) {
                    None => declaration
                        .map(Self::slot_declaration_detail)
                        .unwrap_or_else(|| format!("slot {slot} has no proven value")),
                    Some(RuntimeValue::Unknown) => declaration
                        .map(Self::slot_declaration_detail)
                        .unwrap_or_else(|| format!("slot {slot} has no proven value")),
                    Some(_) if !path.is_empty() => format!(
                        "the proven slot value has no proven path {}",
                        path.join(".")
                    ),
                    Some(_) => format!("slot {slot} has no proven value"),
                }
            }
            sm::Expr::Item { list, path } => {
                if !scope.items.contains_key(list) {
                    format!("list item {list} has no proven value")
                } else if !path.is_empty() {
                    format!("the list item has no proven path {}", path.join("."))
                } else {
                    format!("list item {list} has no proven value")
                }
            }
            sm::Expr::Binding { name, path } => {
                if !scope.bindings.contains_key(name) {
                    format!("binding {name} has no proven value")
                } else if !path.is_empty() {
                    format!("the binding has no proven path {}", path.join("."))
                } else {
                    format!("binding {name} has no proven value")
                }
            }
            sm::Expr::Context { context, path, .. } => {
                let suffix = if path.is_empty() {
                    String::new()
                } else {
                    format!(" at path {}", path.join("."))
                };
                format!("context {context}{suffix} has no proven provider value")
            }
            sm::Expr::Opaque { text, .. } => format!(
                "opaque expression {} has no proven input in the selected state",
                source_excerpt(text, 84)
            ),
            sm::Expr::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                let mut budget = 1_024;
                let condition_value = self.eval_expr(condition, scope, None, &mut budget);
                if !condition_value.known {
                    return format!(
                        "its condition is unproven ({})",
                        self.unproven_detail(condition, scope, depth + 1)
                    );
                }
                let branch = if truthy(&condition_value.value) {
                    consequent
                } else {
                    alternate
                };
                format!(
                    "the selected conditional arm is unproven ({})",
                    self.unproven_detail(branch, scope, depth + 1)
                )
            }
            sm::Expr::Binary { left, right, .. } => {
                let mut budget = 1_024;
                let left_value = self.eval_expr(left, scope, None, &mut budget);
                if !left_value.known {
                    return format!(
                        "its left operand is unproven ({})",
                        self.unproven_detail(left, scope, depth + 1)
                    );
                }
                let right_value = self.eval_expr(right, scope, None, &mut budget);
                if !right_value.known {
                    return format!(
                        "its right operand is unproven ({})",
                        self.unproven_detail(right, scope, depth + 1)
                    );
                }
                "the operator cannot prove a value from these operands".to_owned()
            }
            sm::Expr::Unary { value, .. } => format!(
                "its operand is unproven ({})",
                self.unproven_detail(value, scope, depth + 1)
            ),
            sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
                let mut budget = 1_024;
                if !self.eval_expr(object, scope, None, &mut budget).known {
                    return format!(
                        "its object is unproven ({})",
                        self.unproven_detail(object, scope, depth + 1)
                    );
                }
                if !self.eval_expr(key, scope, None, &mut budget).known {
                    return format!(
                        "its key is unproven ({})",
                        self.unproven_detail(key, scope, depth + 1)
                    );
                }
                "the indexed key is absent from the proven value".to_owned()
            }
            sm::Expr::Array { items } => {
                for item in items {
                    let mut budget = 1_024;
                    if !self.eval_expr(item, scope, None, &mut budget).known {
                        return format!(
                            "an array item is unproven ({})",
                            self.unproven_detail(item, scope, depth + 1)
                        );
                    }
                }
                "the array cannot be proven".to_owned()
            }
            sm::Expr::Object { properties } => {
                for (key, value) in properties {
                    let mut budget = 1_024;
                    if !self.eval_expr(value, scope, None, &mut budget).known {
                        return format!(
                            "object property {key} is unproven ({})",
                            self.unproven_detail(value, scope, depth + 1)
                        );
                    }
                }
                "the object cannot be proven".to_owned()
            }
            sm::Expr::Record { base, fields } => {
                if let Some(base) = base {
                    let mut budget = 1_024;
                    if !self.eval_expr(base, scope, None, &mut budget).known {
                        return format!(
                            "its base record is unproven ({})",
                            self.unproven_detail(base, scope, depth + 1)
                        );
                    }
                }
                for (key, value) in fields {
                    let mut budget = 1_024;
                    if !self.eval_expr(value, scope, None, &mut budget).known {
                        return format!(
                            "record field {key} is unproven ({})",
                            self.unproven_detail(value, scope, depth + 1)
                        );
                    }
                }
                "the record cannot be proven".to_owned()
            }
            sm::Expr::SelectRows { source, .. }
            | sm::Expr::Project { source, .. }
            | sm::Expr::Entries { source }
            | sm::Expr::MapPairs { source } => format!(
                "its source is unproven ({})",
                self.unproven_detail(source, scope, depth + 1)
            ),
            sm::Expr::ViewportMatches { .. } | sm::Expr::ViewportMedia { .. } => {
                "the viewport, colour scheme, or media feature is not proven".to_owned()
            }
            sm::Expr::ViewportWidth | sm::Expr::ViewportHeight => {
                "the viewport size is not proven".to_owned()
            }
            _ => "the expression cannot be proven from the extracted facts".to_owned(),
        }
    }

    fn unproven_expr_reason(&mut self, expr: &sm::Expr, scope: &Scope) -> String {
        let detail = self.unproven_detail(expr, scope, 0);
        format!("{} - unproven: {}", expr_label(expr), detail)
    }

    fn count_placeholder(&mut self, reason: &str) {
        self.report.placeholders += 1;
        *self
            .report
            .placeholders_by_reason
            .entry(reason.to_owned())
            .or_insert(0) += 1;
    }

    fn placeholder_with_subject(
        &mut self,
        reason: impl Into<String>,
        subject: impl Into<String>,
        location: &sm::Location,
    ) -> sm::Node {
        let reason = reason.into();
        self.count_placeholder(&reason);
        sm::Node::Placeholder(sm::Placeholder {
            id: "dui-expand-placeholder".to_owned(),
            reason,
            subject: Some(subject.into()),
            location: location.clone(),
        })
    }

    fn placeholder_for_expr(
        &mut self,
        reason: impl Into<String>,
        expr: &sm::Expr,
        location: &sm::Location,
    ) -> sm::Node {
        self.placeholder_with_subject(reason, placeholder_subject(expr), location)
    }

    fn rewrite_expr(&mut self, expr: &sm::Expr, scope: &Scope) -> sm::Expr {
        let mut budget = 262_144;
        let value = self.eval_expr(expr, scope, None, &mut budget);
        if value.known
            && let Some(json) = runtime_json(&value.value)
        {
            return sm::Expr::Literal { value: json };
        }
        sm::Expr::Opaque {
            text: expr_label(expr),
            reads: Vec::new(),
        }
    }

    fn rewrite_declarations(
        &mut self,
        declarations: &[sm::StyleDeclaration],
        scope: &Scope,
    ) -> Vec<sm::StyleDeclaration> {
        declarations
            .iter()
            .filter_map(|declaration| {
                let mut declaration = declaration.clone();
                if let Some(when) = &mut declaration.when
                    && let Some(expr) = &when.expr
                {
                    let rewritten = self.rewrite_expr(expr, scope);
                    when.expr = Some(rewritten);
                }
                if let Some(when) = &mut declaration.when
                    && let (Some(sm::Expr::Literal { value }), Some(equals)) =
                        (&when.expr, &when.equals)
                {
                    if value != equals {
                        return None;
                    }
                    when.expr = None;
                    when.equals = None;
                    if when.min_width.is_none()
                        && when.max_width.is_none()
                        && when.interaction.is_none()
                        && when.color_scheme.is_none()
                    {
                        declaration.when = None;
                    }
                }
                Some(declaration)
            })
            .collect()
    }

    fn literal_expr(value: &RuntimeValue) -> Option<sm::Expr> {
        runtime_json(value).map(|value| sm::Expr::Literal { value })
    }

    fn object_entries(value: &RuntimeValue) -> Option<Vec<(String, RuntimeValue)>> {
        match value {
            RuntimeValue::Object(object) => Some(
                object
                    .fields
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
            _ => None,
        }
    }

    fn object_can_carry_key(object: &RuntimeObject, key: &str) -> bool {
        object.fields.contains_key(key) || (!object.closed && !object.excluded_keys.contains(key))
    }

    fn note_open_object_class_keys(
        object: &RuntimeObject,
        class_values: &mut BTreeMap<String, class_expr::ClassText>,
    ) {
        let key = "className";
        if !object.fields.contains_key(key) && Self::object_can_carry_key(object, key) {
            class_values.insert(key.to_owned(), class_expr::ClassText::unknown());
        }
    }

    fn complete_scalar_style(object: &RuntimeObject) -> bool {
        object.closed
            && object.fields.values().all(|value| {
                matches!(
                    value,
                    RuntimeValue::Undefined
                        | RuntimeValue::Null
                        | RuntimeValue::String(_)
                        | RuntimeValue::Number(_)
                )
            })
    }

    fn apply_runtime_style_object(
        &self,
        style: &mut Vec<sm::StyleDeclaration>,
        unresolved: &mut Vec<sm::UnresolvedStyle>,
        unmodeled: &mut Vec<sm::UnmodeledStyle>,
        object: &RuntimeObject,
        inline_css: Option<&str>,
        location: &sm::Location,
    ) {
        let (fields, ordered) = declared_fields(object, inline_css, style, unresolved);
        let mut composed: Vec<_> = [
            sm::StyleProperty::Transform,
            sm::StyleProperty::BorderImage,
            sm::StyleProperty::MaskBorder,
        ]
        .into_iter()
        .filter_map(|property| {
            composed_inline(property, &fields, ordered, inline_css)
                .map(|inline| (property, Some(inline)))
        })
        .collect();
        // Without an order, a logical corner can be the last one for any physical corner.
        let logical_corner_wins = !ordered
            && fields.iter().any(|(key, value)| {
                let key = runtime_style_css_key(key);
                matches!(value, RuntimeValue::String(_))
                    && (dui_css::simple::logical_corner_shape(&key).is_some()
                        || dui_css::simple_shorthand::targets(&key).is_some_and(|targets| {
                            targets
                                .iter()
                                .any(|name| dui_css::simple::logical_corner_shape(name).is_some())
                        }))
            });
        let background_input = runtime_background_input(object);
        let mut background_values = background_input
            .as_ref()
            .map(|input| dui_css::cascade::compose_background(input));
        let mask_input = runtime_mask_input(object);
        let mut mask_value = mask_input.as_ref().map(dui_css::mask::compose);
        let complete_scalar_object = Self::complete_scalar_style(object);
        if complete_scalar_object {
            // A number the grammar proves neither as a bare number nor as a length keeps its
            // record of the extraction.
            let unproven: Vec<String> = fields
                .iter()
                .filter_map(|(key, value)| match value {
                    RuntimeValue::Number(number)
                        if !runtime_number_typed_key(key)
                            && runtime_number_css(&runtime_style_css_key(key), *number)
                                .is_none() =>
                    {
                        Some(key.to_string())
                    }
                    _ => None,
                })
                .collect();
            unresolved.retain(|item| {
                item.syntax != sm::StyleSyntax::Inline
                    || unproven.iter().any(|key| {
                        let text = item.text.trim_start();
                        text.starts_with(&format!("{key}:"))
                            || text.starts_with(&format!("{}:", runtime_style_css_key(key)))
                    })
            });
        }
        for (key, value) in fields {
            let css_key = runtime_style_css_key(key);
            let converted;
            let value = match value {
                RuntimeValue::Number(number) if !runtime_number_typed_key(key) => {
                    match runtime_number_css(&css_key, *number) {
                        Some(text) => {
                            converted = RuntimeValue::String(text);
                            &converted
                        }
                        // The unresolved record of the extraction stays.
                        None => continue,
                    }
                }
                _ => value,
            };
            if matches!(
                value,
                RuntimeValue::Undefined
                    | RuntimeValue::Null
                    | RuntimeValue::String(_)
                    | RuntimeValue::Number(_)
            ) {
                unresolved.retain(|item| {
                    !(item.syntax == sm::StyleSyntax::Inline
                        && (item.text.trim_start().starts_with(&format!("{}:", key))
                            || item.text.trim_start().starts_with(&format!("{}:", css_key))))
                });
            }
            if matches!(value, RuntimeValue::Undefined | RuntimeValue::Null) {
                continue;
            }
            let mut parsed = Vec::new();
            let mut parsed_importance = Some(false);
            let mut parsed_text = None;
            let composed_property = dui_css::properties::composition_input(&css_key)
                .filter(|property| composed.iter().any(|(composed, _)| composed == property));
            if let Some((property, inline)) = composed
                .iter_mut()
                .find(|(property, _)| Some(*property) == composed_property)
                && let Some(inline) = inline.take()
            {
                // The cascade pass composes the declarations with the rule winners.
                if inline.text.is_empty() && inline.unknown.is_none() {
                    style.retain(|declaration| {
                        declaration.property != *property
                            || declaration.from.syntax != sm::StyleSyntax::Inline
                            || declaration.when.is_some()
                    });
                } else {
                    let reason = inline
                        .unknown
                        .unwrap_or(dui_css::syntax::INLINE_COMPOSITION_REASON);
                    let value = sm::StyleValue::Unresolved {
                        text: inline.text.clone(),
                        reason: reason.into(),
                        refinement: None,
                    };
                    let importance =
                        (reason != dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON).then_some(false);
                    self.write_inline(style, *property, value, importance, inline.text, location);
                }
            }
            match (key.as_str(), value) {
                _ if composed_property.is_some() && css_key != "border" => {}
                ("width", RuntimeValue::Number(value)) => parsed.push((
                    sm::StyleProperty::Width,
                    sm::StyleValue::Length {
                        value: *value,
                        unit: sm::LengthUnit::Px,
                    },
                )),
                ("height", RuntimeValue::Number(value)) => parsed.push((
                    sm::StyleProperty::Height,
                    sm::StyleValue::Length {
                        value: *value,
                        unit: sm::LengthUnit::Px,
                    },
                )),
                ("aspectRatio", RuntimeValue::Number(value))
                    if value.is_finite() && *value > 0.0 =>
                {
                    parsed.push((
                        sm::StyleProperty::AspectRatio,
                        sm::StyleValue::Number { value: *value },
                    ));
                }
                ("opacity", RuntimeValue::Number(value)) => parsed.push((
                    sm::StyleProperty::Opacity,
                    sm::StyleValue::Number { value: *value },
                )),
                ("tabSize", RuntimeValue::Number(value)) if value.is_finite() && *value >= 0.0 => {
                    parsed.push((
                        sm::StyleProperty::TabSize,
                        sm::StyleValue::Number { value: *value },
                    ));
                }
                (_, RuntimeValue::String(raw)) if !key.starts_with("--") => {
                    let raw_value = raw.trim();
                    let (value_without_importance, importance) =
                        dui_css::syntax::split_declaration_importance(raw_value);
                    // A style object is script data handed to a UI runtime, not CSS
                    // text: a trailing `!important` is not declaration syntax here, so
                    // the runtime decides what (if anything) it applies.
                    let runtime_decides = importance == Some(true);
                    parsed_importance = if runtime_decides { None } else { importance };
                    let raw = if runtime_decides {
                        value_without_importance.to_owned()
                    } else {
                        raw_value.to_owned()
                    };
                    let text = format!("{css_key}: {raw_value};");
                    let from = sm::StyleSource {
                        syntax: sm::StyleSyntax::Inline,
                        text: text.clone(),
                        location: location.clone(),
                    };
                    parsed_text = Some(text.clone());
                    let declaration = dui_css::expand_declaration(&css_key, &raw, false, from);
                    let mut recorded = false;
                    let shared_background = background_input.is_some()
                        && dui_css::cascade::background_input_property(&css_key);
                    let shared_mask =
                        mask_input.is_some() && dui_css::mask::input_property(&css_key);
                    for longhand in declaration
                        .longhands
                        .iter()
                        .chain(declaration.omitted_longhand_resets.iter())
                    {
                        let properties = if runtime_decides {
                            dui_css::properties::affected(&longhand.css_property)
                        } else {
                            let projected = dui_css::properties::projected(
                                &longhand.css_property,
                                &longhand.value,
                            );
                            // `projected` lists both inline sides for a physical inline margin
                            // or padding; in horizontal-tb ltr the longhand names one of them.
                            let inline_side = matches!(
                                longhand.css_property.as_str(),
                                "margin-left" | "margin-right" | "padding-left" | "padding-right"
                            );
                            match cascade::horizontal_ltr_target(&longhand.css_property) {
                                Some(property) if inline_side && projected.contains(&property) => {
                                    vec![property]
                                }
                                Some(_) | None => projected,
                            }
                        };
                        // A logical corner names a physical one only in a proven writing
                        // mode, which a style object does not give.
                        let logical_corner =
                            dui_css::simple::logical_corner_shape(&longhand.css_property).is_some();
                        if dui_css::motion::CSS_PROPERTIES.contains(&longhand.css_property.as_str())
                        {
                            dui_css::motion::record_inline(
                                unmodeled,
                                unresolved,
                                &longhand.css_property,
                                &text,
                                location,
                            );
                            recorded = true;
                            continue;
                        }
                        for property in properties {
                            if Some(property) == composed_property {
                                recorded = true;
                                continue;
                            }
                            if logical_corner_wins
                                && dui_css::simple::physical_corner_shape(&longhand.css_property)
                            {
                                recorded = true;
                                continue;
                            }
                            if logical_corner && !runtime_decides {
                                parsed.push((
                                    property,
                                    sm::StyleValue::Unresolved {
                                        text: raw.clone(),
                                        reason: LOGICAL_CORNER_WRITING_MODE.into(),
                                        refinement: None,
                                    },
                                ));
                                continue;
                            }
                            if shared_background
                                && dui_css::cascade::background_composed_model_property(property)
                                || shared_mask && property == sm::StyleProperty::MaskLayers
                            {
                                continue;
                            }
                            let value = if runtime_decides {
                                sm::StyleValue::Unresolved {
                                    text: raw_value.to_owned(),
                                    reason: dui_css::syntax::STYLE_OBJECT_IMPORTANT_REASON.into(),
                                    refinement: None,
                                }
                            } else if let Some(radius) = dui_css::corner_radius::inline_value(
                                &longhand.css_property,
                                property,
                                &longhand.value,
                            ) {
                                radius
                            } else if sm::accepts_style_value(property, &longhand.value)
                                || cascade::border_width_keyword_value(property, &longhand.value)
                                || cascade::outline_width_keyword_value(property, &longhand.value)
                            {
                                longhand.value.clone()
                            } else {
                                sm::StyleValue::Unresolved {
                                    text: raw.clone(),
                                    reason: NO_NEUTRAL_TYPED_REPRESENTATION.into(),
                                    refinement: None,
                                }
                            };
                            parsed.push((property, value));
                        }
                    }
                    if shared_background && let Some(values) = background_values.take() {
                        parsed.extend(values);
                    }
                    if shared_mask && let Some(value) = mask_value.take() {
                        parsed.push((sm::StyleProperty::MaskLayers, value));
                    }
                    if parsed.is_empty()
                        && !recorded
                        && !css_key.is_empty()
                        && !shared_background
                        && !shared_mask
                    {
                        let effect = dui_css::property_effects::classify(&css_key);
                        if !unmodeled.iter().any(|entry| entry.css_property == css_key) {
                            unmodeled.push(sm::UnmodeledStyle {
                                substituted_value: None,
                                css_property: css_key.clone(),
                                syntax: sm::StyleSyntax::Inline,
                                text: text.clone(),
                                affects_paint: effect.affects_paint,
                                affects_layout: effect.affects_layout,
                                location: location.clone(),
                            });
                        }
                        if effect.degrades() {
                            unresolved.push(sm::UnresolvedStyle {
                                css_property: Some(css_key.clone()),
                                syntax: sm::StyleSyntax::Inline,
                                text,
                                reason: format!("unmodeled property {css_key}"),
                                location: location.clone(),
                            });
                        }
                    }
                }
                _ => {}
            }
            for (property, value) in parsed {
                let text = parsed_text.clone().unwrap_or_else(|| key.clone());
                self.write_inline(style, property, value, parsed_importance, text, location);
            }
        }
    }

    /// Writes one inline value over what the element already has for the property.
    fn write_inline(
        &self,
        style: &mut Vec<sm::StyleDeclaration>,
        property: sm::StyleProperty,
        value: sm::StyleValue,
        importance: Option<bool>,
        text: String,
        location: &sm::Location,
    ) {
        let from = sm::StyleSource {
            syntax: sm::StyleSyntax::Inline,
            text,
            location: location.clone(),
        };
        let pending = matches!(
            &value,
            sm::StyleValue::Unresolved { reason, .. }
                if reason == dui_css::syntax::INLINE_COMPOSITION_REASON
        );
        if let Some(existing) = style
            .iter_mut()
            .find(|declaration| declaration.property == property)
        {
            // The executed tree may carry the same inline declaration
            // twice: the host-proven source entry and the live style
            // object. Retain its source only on an exact match. A
            // dynamic source expression still uses the runtime origin.
            let same_inline = self.executed_document
                && existing.from.syntax == sm::StyleSyntax::Inline
                && existing.from.text == from.text
                && (pending || existing.value == value && existing.important == importance)
                && existing.when.is_none()
                && existing.cascade.is_none();
            if pending {
                existing.when = None;
            }
            existing.value = value;
            existing.important = importance;
            existing.cascade = None;
            if !same_inline {
                existing.from = from;
            }
            return;
        }
        style.push(sm::StyleDeclaration {
            important: importance,
            property,
            value,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from,
        });
    }

    fn evaluate_element_props(
        &mut self,
        props: &BTreeMap<String, sm::Expr>,
        prop_sources: &[sm::Expr],
        scope: &Scope,
    ) -> (BTreeMap<String, RuntimeValue>, bool) {
        let mut out: BTreeMap<String, RuntimeValue> = BTreeMap::new();
        let mut attrs_closed = true;
        for source in prop_sources {
            let mut budget = 262_144;
            let value = self.eval_expr(source, scope, None, &mut budget);
            if value.known
                && let Some(entries) = Self::object_entries(&value.value)
            {
                if let RuntimeValue::Object(object) = &value.value
                    && !object.closed
                {
                    attrs_closed = false;
                    for key in out.keys().cloned().collect::<Vec<_>>() {
                        if !object.excluded_keys.contains(&key) {
                            out.insert(key, RuntimeValue::Unknown);
                        }
                    }
                }
                for (key, value) in entries {
                    out.insert(key, value);
                }
                continue;
            }
            if let Some(fields) = self.unresolved_spread_fields(source, scope, &mut budget) {
                for (key, field) in fields {
                    out.insert(
                        key,
                        if field.known {
                            field.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
            } else {
                attrs_closed = false;
                for key in out.keys().cloned().collect::<Vec<_>>() {
                    out.insert(key, RuntimeValue::Unknown);
                }
            }
        }
        for (name, expr) in props {
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            if !value.known {
                if name.starts_with("...") {
                    attrs_closed = false;
                } else {
                    out.insert(name.clone(), RuntimeValue::Unknown);
                }
                continue;
            }
            if matches!(value.value, RuntimeValue::Undefined | RuntimeValue::Null) {
                out.remove(name);
                continue;
            }
            if name.starts_with("...") {
                if let RuntimeValue::Object(object) = &value.value {
                    if !object.closed {
                        attrs_closed = false;
                    }
                    for (key, value) in object.fields.iter() {
                        out.insert(key.clone(), value.clone());
                    }
                } else {
                    attrs_closed = false;
                }
            } else {
                out.insert(name.clone(), value.value);
            }
        }
        (out, attrs_closed)
    }

    fn expr_runtime(expr: &sm::Expr) -> Option<RuntimeValue> {
        match expr {
            sm::Expr::Literal { value } => Some(exact_json_runtime(value)),
            _ => None,
        }
    }

    fn merge_delegated_node(
        &mut self,
        node: sm::Node,
        delegated: &BTreeMap<String, RuntimeValue>,
        contexts: &Option<Rc<BTreeMap<String, Eval>>>,
        class_unproven: bool,
        delegated_attrs_closed: bool,
    ) -> sm::Node {
        match node {
            sm::Node::Element(mut element) => {
                // A later delegation may change even a previously proven host.
                if let Some(facts) = self.dom_facts.get_mut(&element.id) {
                    facts.host = None;
                }
                if !delegated_attrs_closed {
                    self.dom_facts
                        .insert(element.id.clone(), DomFacts::default());
                }
                let render_class = element.props.get("className").and_then(Self::expr_runtime);
                if let Some(internal_class) = delegated.get("className") {
                    let merged = match (render_class, internal_class.clone()) {
                        (Some(render), internal) => RuntimeValue::Array(vec![render, internal]),
                        (None, internal) => internal,
                    };
                    if let Some(expr) = Self::literal_expr(&merged) {
                        element.props.insert("className".into(), expr);
                    }
                    if element.module.is_none() {
                        element.unresolved_style.push(sm::UnresolvedStyle {
                            css_property: None,
                            syntax: sm::StyleSyntax::Class,
                            text: "useRender merged className".into(),
                            reason: "Delegated classes were not part of the source element cascade"
                                .into(),
                            location: element.location.clone(),
                        });
                    }
                }
                if class_unproven {
                    element.unresolved_style.push(sm::UnresolvedStyle {
                        css_property: None,
                        syntax: sm::StyleSyntax::Class,
                        text: "useRender delegated className".into(),
                        reason: "Delegated className expression could not be proven".into(),
                        location: element.location.clone(),
                    });
                }
                match (delegated.get("style"), element.props.get("style").cloned()) {
                    (Some(internal), Some(render_expr)) => {
                        let render = Self::expr_runtime(&render_expr);
                        let merged = match (internal, render) {
                            (
                                RuntimeValue::Object(internal),
                                Some(RuntimeValue::Object(render)),
                            ) => {
                                let mut fields = internal.fields.clone();
                                fields.extend(render.fields.clone());
                                RuntimeValue::Object(Rc::new(RuntimeObject {
                                    excluded_keys: BTreeSet::new(),
                                    fields,
                                    closed: internal.closed && render.closed,
                                }))
                            }
                            (internal, _) => internal.clone(),
                        };
                        if let Some(expr) = Self::literal_expr(&merged) {
                            element.props.insert("style".into(), expr);
                        }
                    }
                    (Some(internal), None) => {
                        if let Some(expr) = Self::literal_expr(internal) {
                            element.props.insert("style".into(), expr);
                        }
                    }
                    _ => {}
                }
                for (key, value) in delegated {
                    if matches!(key.as_str(), "className" | "style" | "children" | "ref")
                        || key.starts_with("...")
                        || (key.starts_with("on")
                            && key.chars().nth(2).is_some_and(|c| c.is_uppercase()))
                    {
                        continue;
                    }
                    if element.props.contains_key(key) {
                        continue;
                    }
                    if let Some(expr) = Self::literal_expr(value) {
                        element.props.insert(key.clone(), expr);
                    }
                }
                if element.children.is_empty()
                    && let Some(children) = delegated.get("children")
                {
                    match children {
                        RuntimeValue::NodeContent(content) => {
                            element.children = self.expand_content(content, contexts);
                        }
                        RuntimeValue::String(text) => {
                            element.children = vec![sm::Node::Text(sm::Text {
                                id: format!("{}/children", element.id),
                                parts: vec![sm::Expr::Literal {
                                    value: Value::String(text.clone()),
                                }],
                                location: element.location.clone(),
                            })];
                        }
                        RuntimeValue::Number(number) => {
                            element.children = vec![sm::Node::Text(sm::Text {
                                id: format!("{}/children", element.id),
                                parts: vec![sm::Expr::Literal {
                                    value: Value::String(
                                        runtime_string(&RuntimeValue::Number(*number))
                                            .unwrap_or_default(),
                                    ),
                                }],
                                location: element.location.clone(),
                            })];
                        }
                        _ => {}
                    }
                }
                sm::Node::Element(element)
            }
            sm::Node::Fragment(mut fragment) => {
                fragment.children = fragment
                    .children
                    .into_iter()
                    .map(|child| {
                        self.merge_delegated_node(
                            child,
                            delegated,
                            contexts,
                            class_unproven,
                            delegated_attrs_closed,
                        )
                    })
                    .collect();
                sm::Node::Fragment(fragment)
            }
            other => other,
        }
    }

    fn props_model(values: BTreeMap<String, RuntimeValue>) -> BTreeMap<String, sm::Expr> {
        values
            .into_iter()
            .filter(|(name, value)| {
                name != "children"
                    && !matches!(
                        value,
                        RuntimeValue::Undefined
                            | RuntimeValue::Null
                            | RuntimeValue::NodeContent(_)
                            | RuntimeValue::FunctionContent(_)
                    )
            })
            .filter_map(|(name, value)| {
                if matches!(value, RuntimeValue::Unknown) {
                    return Some((
                        name,
                        sm::Expr::Opaque {
                            text: "unproven runtime value".into(),
                            reads: vec![],
                        },
                    ));
                }
                Self::literal_expr(&value).map(|expr| (name, expr))
            })
            .collect()
    }

    fn expand_runtime_children(
        &mut self,
        value: &RuntimeValue,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        match value {
            RuntimeValue::Undefined | RuntimeValue::Null | RuntimeValue::Bool(_) => Vec::new(),
            RuntimeValue::String(text) => vec![sm::Node::Text(sm::Text {
                id: format!("dui-runtime-child-{}", self.runtime_elements),
                parts: vec![sm::Expr::Literal {
                    value: Value::String(text.clone()),
                }],
                location: runtime_location(scope),
            })],
            RuntimeValue::Number(number) => vec![sm::Node::Text(sm::Text {
                id: format!("dui-runtime-child-{}", self.runtime_elements),
                parts: vec![sm::Expr::Literal {
                    value: Value::String(
                        runtime_string(&RuntimeValue::Number(*number)).unwrap_or_default(),
                    ),
                }],
                location: runtime_location(scope),
            })],
            RuntimeValue::Array(items) => {
                let items = items.clone();
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.expand_runtime_children(&item, scope, stack));
                }
                out
            }
            RuntimeValue::LocalArray(items) => {
                let items = items.borrow().clone();
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.expand_runtime_children(&item, scope, stack));
                }
                out
            }
            RuntimeValue::NodeContent(content) => {
                let content = content.clone();
                self.expand_content(&content, &scope.contexts)
            }
            RuntimeValue::Object(_) if as_runtime_element(value).is_some() => {
                self.expand_runtime_element(value, scope, stack)
            }
            _ => Vec::new(),
        }
    }

    fn expand_runtime_value(
        &mut self,
        value: &RuntimeValue,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        if as_runtime_element(value).is_some() {
            return self.expand_runtime_element(value, scope, stack);
        }
        self.expand_runtime_children(value, scope, stack)
    }

    /// Expand a framework element value produced by the bounded createElement/jsx lowering.
    /// Component tags are called as pure functions with `(props, ref)`; intrinsic tags use
    /// the same element pipeline as statically lowered JSX. No package code ever executes.
    fn expand_runtime_element(
        &mut self,
        value: &RuntimeValue,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let Some((tag, props)) = as_runtime_element(value) else {
            return Vec::new();
        };
        let (tag, props) = (tag.clone(), props.clone());
        if let RuntimeValue::PureFunction(function) = &tag {
            if scope.pure_depth >= 24 {
                return vec![self.placeholder_with_subject(
                    "component recursion limit",
                    "component",
                    &runtime_location(scope),
                )];
            }
            let function = function.clone();
            let mut fields = props.fields.clone();
            let reference = fields.remove("ref").unwrap_or(RuntimeValue::Undefined);
            let props_value = RuntimeValue::Object(Rc::new(RuntimeObject {
                excluded_keys: BTreeSet::new(),
                fields,
                closed: props.closed,
            }));
            let mut nested = function.scope.clone();
            nested.contexts = scope.contexts.clone();
            nested.viewport = scope.viewport.or(nested.viewport);
            nested.pure_depth = scope.pure_depth + 1;
            nested.runtime_location = scope.runtime_location.clone();
            for (index, parameter) in function.parameters.iter().enumerate() {
                let argument = match index {
                    0 => Some(Eval::known(props_value.clone())),
                    1 => Some(Eval::known(reference.clone())),
                    _ => None,
                };
                Self::bind_pure_parameter(&mut nested, parameter, argument);
            }
            let mut budget = 262_144;
            let result = self.eval_expr(&function.body, &nested, None, &mut budget);
            if !result.known {
                return vec![self.placeholder_with_subject(
                    "package component result is unproven",
                    "component",
                    &runtime_location(scope),
                )];
            }
            return self.expand_runtime_value(&result.value, &nested, stack);
        }
        let RuntimeValue::String(tag) = tag else {
            return vec![self.placeholder_with_subject(
                "element type is unproven",
                "element",
                &runtime_location(scope),
            )];
        };
        let supported = matches!(
            tag.as_str(),
            "div"
                | "span"
                | "svg"
                | "path"
                | "circle"
                | "rect"
                | "line"
                | "polyline"
                | "polygon"
                | "ellipse"
                | "g"
                | "defs"
                | "use"
                | "title"
                | "a"
                | "button"
                | "input"
                | "img"
                | "p"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "ul"
                | "ol"
                | "li"
                | "table"
                | "thead"
                | "tbody"
                | "tr"
                | "th"
                | "td"
                | "form"
                | "label"
                | "select"
                | "option"
                | "textarea"
                | "main"
                | "section"
                | "article"
                | "header"
                | "footer"
                | "nav"
                | "aside"
                | "small"
                | "strong"
                | "em"
                | "code"
                | "pre"
                | "br"
                | "hr"
        );
        if !supported {
            return vec![self.placeholder_with_subject(
                "unsupported intrinsic element",
                &tag,
                &runtime_location(scope),
            )];
        }
        self.runtime_elements += 1;
        let id = format!("dui-runtime-element-{}", self.runtime_elements);
        let children_value = props.fields.get("children").cloned();
        let children = children_value
            .map(|value| self.expand_runtime_children(&value, scope, stack))
            .unwrap_or_default();
        let mut prop_exprs = BTreeMap::new();
        for (key, value) in &props.fields {
            if matches!(key.as_str(), "children" | "ref")
                || matches!(value, RuntimeValue::Undefined | RuntimeValue::Null)
            {
                continue;
            }
            if let Some(expr) = Self::literal_expr(value) {
                prop_exprs.insert(key.clone(), expr);
            }
        }
        self.expand_element_like(
            ElementInput {
                id: &id,
                tag: &tag,
                role: None,
                role_provenance: None,
                module: None,
                package: None,
                prop_sources: &[],
                props: &prop_exprs,
                class_evidence: None,
                style: &[],
                unresolved_style: &[],
                unmodeled_style: &[],
                children: &children,
                shadow_root: None,
                drawing: None,
                location: &runtime_location(scope),
            },
            scope,
            stack,
        )
    }

    fn is_route_outlet_element(role: Option<sm::ElementRole>, children: &[sm::Node]) -> bool {
        role == Some(sm::ElementRole::RouteOutlet) && children.is_empty()
    }

    fn nodes_contain_placeholder(nodes: &[sm::Node]) -> bool {
        nodes.iter().any(|node| match node {
            sm::Node::Placeholder(_) => true,
            sm::Node::Element(element) => Self::nodes_contain_placeholder(&element.children),
            sm::Node::Fragment(fragment) => Self::nodes_contain_placeholder(&fragment.children),
            sm::Node::Layer(layer) => Self::nodes_contain_placeholder(&layer.children),
            sm::Node::Text(_)
            | sm::Node::Instance(_)
            | sm::Node::Branch(_)
            | sm::Node::List(_)
            | sm::Node::Outlet(_)
            | sm::Node::RenderFunction(_)
            | sm::Node::Invoke(_)
            | sm::Node::CreateElement(_) => false,
        })
    }

    fn content_carries_route_outlet(
        content: &NodeContent,
        target: &Rc<RouteOutlet>,
        depth: usize,
    ) -> bool {
        if depth > 16 {
            return false;
        }
        if content
            .route_outlet
            .as_ref()
            .is_some_and(|outlet| Rc::ptr_eq(outlet, target))
        {
            return true;
        }
        Self::nodes_reference_route_outlet(&content.nodes, &content.scope, target, depth + 1)
    }

    fn nodes_reference_route_outlet(
        nodes: &[sm::Node],
        scope: &Scope,
        target: &Rc<RouteOutlet>,
        depth: usize,
    ) -> bool {
        nodes.iter().any(|node| match node {
            sm::Node::Outlet(outlet) => matches!(
                scope.slots.get(&outlet.slot),
                Some(RuntimeValue::NodeContent(content))
                    if Self::content_carries_route_outlet(content, target, depth)
            ),
            sm::Node::Element(element) => {
                Self::is_route_outlet_element(element.role, &element.children)
                    || Self::nodes_reference_route_outlet(&element.children, scope, target, depth)
            }
            sm::Node::Fragment(fragment) => {
                Self::nodes_reference_route_outlet(&fragment.children, scope, target, depth)
            }
            sm::Node::Layer(layer) => {
                Self::nodes_reference_route_outlet(&layer.children, scope, target, depth)
            }
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| Self::nodes_reference_route_outlet(&arm.children, scope, target, depth)),
            sm::Node::List(list) => {
                Self::nodes_reference_route_outlet(&list.children, scope, target, depth)
            }
            sm::Node::RenderFunction(function) => {
                Self::nodes_reference_route_outlet(&function.children, scope, target, depth)
            }
            sm::Node::CreateElement(create) => {
                Self::nodes_reference_route_outlet(&create.children, scope, target, depth)
            }
            sm::Node::Instance(instance) => {
                Self::nodes_reference_route_outlet(&instance.children, scope, target, depth)
            }
            sm::Node::Text(_) | sm::Node::Invoke(_) | sm::Node::Placeholder(_) => false,
        })
    }

    fn nodes_contain_router_outlet(
        &self,
        nodes: &[sm::Node],
        visited: &mut BTreeSet<String>,
    ) -> bool {
        nodes.iter().any(|node| match node {
            sm::Node::Element(element) => {
                Self::is_route_outlet_element(element.role, &element.children)
                    || self.nodes_contain_router_outlet(&element.children, visited)
            }
            sm::Node::Fragment(fragment) => {
                self.nodes_contain_router_outlet(&fragment.children, visited)
            }
            sm::Node::Layer(layer) => self.nodes_contain_router_outlet(&layer.children, visited),
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| self.nodes_contain_router_outlet(&arm.children, visited)),
            sm::Node::List(list) => self.nodes_contain_router_outlet(&list.children, visited),
            sm::Node::RenderFunction(function) => {
                self.nodes_contain_router_outlet(&function.children, visited)
            }
            sm::Node::CreateElement(create) => {
                self.nodes_contain_router_outlet(&create.children, visited)
            }
            sm::Node::Instance(instance) => {
                self.nodes_contain_router_outlet(&instance.children, visited)
                    || (visited.insert(instance.component.clone())
                        && self
                            .components
                            .get(instance.component.as_str())
                            .is_some_and(|component| {
                                self.nodes_contain_router_outlet(
                                    std::slice::from_ref(&component.root),
                                    visited,
                                )
                            }))
            }
            sm::Node::Outlet(_)
            | sm::Node::Text(_)
            | sm::Node::Invoke(_)
            | sm::Node::Placeholder(_) => false,
        })
    }

    fn nodes_contain_route_outlet(
        &self,
        nodes: &[sm::Node],
        scope: &Scope,
        target: &Rc<RouteOutlet>,
    ) -> bool {
        Self::nodes_reference_route_outlet(nodes, scope, target, 0)
            || self.nodes_contain_router_outlet(nodes, &mut BTreeSet::new())
    }

    fn expand_layout_chain(
        &mut self,
        chain: &[String],
        contexts: Option<Rc<BTreeMap<String, Eval>>>,
        viewport: Option<Viewport>,
        target_location: &sm::Location,
    ) -> Vec<sm::Node> {
        let Some((outer, rest)) = chain.split_first() else {
            return Vec::new();
        };
        if rest.is_empty() {
            return self.expand_component(
                outer,
                ComponentProps {
                    values: BTreeMap::new(),
                    unproven: BTreeMap::new(),
                    class_values: BTreeMap::new(),
                },
                &[],
                ComponentExpansionContext {
                    contexts,
                    open_props: false,
                    viewport,
                    route_outlet: None,
                },
            );
        }
        let Some(outer_component) = self.components.get(outer.as_str()).copied() else {
            return vec![self.placeholder_with_subject(
                format!("missing layout component {outer}"),
                "layout",
                target_location,
            )];
        };
        let route_outlet = Rc::new(RouteOutlet {
            chain: rest.to_vec(),
            viewport,
            target_location: target_location.clone(),
            consumed: Rc::new(Cell::new(false)),
            skipped_by_branch: Rc::new(Cell::new(false)),
        });
        let mut props = BTreeMap::new();
        let accepts_children = outer_component
            .slots
            .iter()
            .any(|slot| slot.name == "children" || slot.name.starts_with("..."));
        if accepts_children {
            props.insert(
                "children".to_owned(),
                RuntimeValue::NodeContent(Rc::new(NodeContent {
                    nodes: Vec::new(),
                    scope: static_scope(&BTreeMap::new()),
                    declaration_stack: Vec::new(),
                    route_outlet: Some(route_outlet.clone()),
                })),
            );
        }
        let mut nodes = self.expand_component(
            outer,
            ComponentProps {
                values: props,
                unproven: BTreeMap::new(),
                class_values: BTreeMap::new(),
            },
            &[],
            ComponentExpansionContext {
                contexts,
                open_props: false,
                viewport,
                route_outlet: Some(route_outlet.clone()),
            },
        );
        if !route_outlet.consumed.get()
            && !route_outlet.skipped_by_branch.get()
            && !Self::nodes_contain_placeholder(&nodes)
        {
            nodes.push(self.placeholder_with_subject(
                format!("missing route outlet in layout component {outer}"),
                "outlet",
                &outer_component.location,
            ));
        }
        nodes
    }

    fn expand_content(
        &mut self,
        content: &NodeContent,
        contexts: &Option<Rc<BTreeMap<String, Eval>>>,
    ) -> Vec<sm::Node> {
        if let Some(route_outlet) = &content.route_outlet {
            route_outlet.consumed.set(true);
            return self.expand_layout_chain(
                &route_outlet.chain,
                contexts.clone(),
                route_outlet.viewport,
                &route_outlet.target_location,
            );
        }
        let mut scope = content.scope.clone();
        scope.contexts = contexts.clone();
        self.expand_nodes(&content.nodes, &scope, &content.declaration_stack)
    }

    fn single_child(&mut self, mut children: Vec<sm::Node>, location: &sm::Location) -> sm::Node {
        if children.len() == 1 {
            return children.remove(0);
        }
        if children.is_empty() {
            return self.placeholder_with_subject("empty expansion", "empty", location);
        }
        sm::Node::Element(sm::Element {
            prop_sources: vec![],
            id: "dui-expand-group".to_owned(),
            tag: "div".to_owned(),
            role: Some(sm::ElementRole::Container),
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children,
            shadow_root: None,
            location: location.clone(),
        })
    }

    fn expand_component(
        &mut self,
        id: &str,
        props: ComponentProps,
        stack: &[String],
        context: ComponentExpansionContext,
    ) -> Vec<sm::Node> {
        let ComponentExpansionContext {
            contexts,
            open_props,
            viewport,
            route_outlet,
        } = context;
        let ComponentProps {
            values: props,
            unproven: prop_unproven,
            class_values,
        } = props;
        let Some(component) = self.components.get(id).copied() else {
            return vec![sm::Node::Placeholder(sm::Placeholder {
                id: "dui-expand-missing-component".to_owned(),
                reason: "Unresolved component".to_owned(),
                subject: Some("component".to_owned()),
                location: sm::Location {
                    file: String::new(),
                    line: 0,
                    column: 0,
                    start: 0,
                    end: 0,
                },
            })];
        };
        if stack.iter().any(|entry| entry == id) || stack.len() >= 64 {
            return vec![self.placeholder_with_subject(
                "Unresolved component",
                "component",
                &component.location,
            )];
        }
        let ordinary: BTreeSet<_> = component
            .slots
            .iter()
            .filter(|slot| !slot.name.starts_with("..."))
            .map(|slot| slot.name.clone())
            .collect();
        let rest: BTreeMap<String, RuntimeValue> = props
            .iter()
            .filter(|(key, _)| !ordinary.contains(*key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let closed = !open_props && !rest.keys().any(|key| key.starts_with("..."));
        let excluded_keys = component
            .slots
            .iter()
            .filter(|slot| slot.kind == sm::SlotKind::Prop && !slot.name.starts_with("..."))
            .map(|slot| slot.name.clone())
            .collect();
        let rest_props = RuntimeValue::Object(Rc::new(RuntimeObject {
            excluded_keys,
            fields: rest,
            closed,
        }));
        let mut scope = Scope {
            viewport,
            contexts,
            route_outlet,
            slots: BTreeMap::new(),
            unproven_slots: BTreeMap::new(),
            items: BTreeMap::new(),
            bindings: BTreeMap::new(),
            class_slots: BTreeMap::new(),
            expressions: Rc::new(self.values.expressions.clone()),
            stack: stack.to_vec(),
            pure_depth: 0,
            pure_parameters: BTreeSet::new(),
            runtime_location: None,
        };
        for slot in &component.slots {
            let initial = if slot.name.starts_with("...") {
                Eval::known(rest_props.clone())
            } else if let Some(value) = props.get(&slot.name) {
                Eval::known(value.clone())
            } else if let Some(value) = self.values.slots.get(&slot.id) {
                Eval::known(input_json_runtime(
                    value,
                    self.values.exact_slots.get(&slot.id),
                    false,
                ))
            } else if let Some(initial) = &slot.initial {
                let mut budget = 262_144;
                let evaluated = self.eval_expr(initial, &scope, None, &mut budget);
                if evaluated.known
                    && expr_has_viewport_read(initial)
                    && let Some(value) = runtime_json(&evaluated.value)
                {
                    let size = scope.viewport.map(|viewport| {
                        format!(
                            "{}x{}",
                            viewport.width,
                            viewport
                                .height
                                .map(|height| height.to_string())
                                .unwrap_or_else(|| "unproven-height".into())
                        )
                    });
                    self.viewport_values.push(sm::MockValue {
                        slot: Some(slot.id.clone()),
                        expression: None,
                        value,
                        provenance: format!(
                            "viewport: exact expansion viewport{} at {}:{}",
                            size.map(|size| format!(" {size}")).unwrap_or_default(),
                            slot.location.file,
                            slot.location.line
                        ),
                    });
                }
                evaluated
            } else {
                Eval {
                    known: !stack.is_empty()
                        && closed
                        && slot.kind == sm::SlotKind::Prop
                        && (slot.optional || class_expr::is_class_prop(&slot.name)),
                    value: RuntimeValue::Undefined,
                }
            };
            let unproven = !initial.known || matches!(initial.value, RuntimeValue::Unknown);
            if initial.known {
                scope.slots.insert(slot.id.clone(), initial.value);
            }
            if unproven {
                let detail = prop_unproven
                    .get(&slot.name)
                    .cloned()
                    .unwrap_or_else(|| Self::slot_declaration_detail(slot));
                scope.unproven_slots.insert(slot.id.clone(), detail);
            }
        }
        // Additive first-visit overlays are evaluated only after every first-render
        // slot is in scope. Input states and props remain exact overrides; an unknown
        // asynchronous edge deliberately leaves the first-render value in place.
        for _ in 0..4 {
            let mut changed = false;
            for slot in &component.slots {
                if props.contains_key(&slot.name) || self.values.slots.contains_key(&slot.id) {
                    continue;
                }
                let Some(first_visit) = &slot.first_visit else {
                    continue;
                };
                let mut budget = 65_536;
                let evaluated = self.eval_expr(first_visit, &scope, None, &mut budget);
                if !evaluated.known || matches!(evaluated.value, RuntimeValue::Unknown) {
                    continue;
                }
                let before = scope.slots.get(&slot.id).and_then(runtime_json);
                let after = runtime_json(&evaluated.value);
                if before != after {
                    scope.slots.insert(slot.id.clone(), evaluated.value);
                    scope.unproven_slots.remove(&slot.id);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for slot in &component.slots {
            if let Some(class_value) = class_values.get(&slot.name) {
                scope
                    .class_slots
                    .insert(slot.id.clone(), class_value.clone());
            } else if class_expr::is_class_prop(&slot.name)
                && let Some(RuntimeValue::String(text)) = scope.slots.get(&slot.id)
            {
                scope
                    .class_slots
                    .insert(slot.id.clone(), class_expr::ClassText::literal(text));
            }
        }
        let mut nested_stack = stack.to_vec();
        nested_stack.push(id.to_owned());
        scope.stack = nested_stack.clone();
        self.expand_nodes(std::slice::from_ref(&component.root), &scope, &nested_stack)
    }

    fn expand_nodes(
        &mut self,
        nodes: &[sm::Node],
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let mut out = Vec::new();
        for node in nodes {
            out.extend(self.expand_node(node, scope, stack));
        }
        out
    }

    fn class_exprs_in_ordered_source(expr: &sm::Expr) -> Vec<(String, sm::Expr)> {
        fn visit(expr: &sm::Expr, out: &mut Vec<(String, sm::Expr)>) {
            match expr {
                sm::Expr::Object { properties } => {
                    for (key, value) in properties {
                        if class_expr::is_class_prop(key) {
                            out.retain(|(existing, _)| existing != key);
                            out.push((key.clone(), value.clone()));
                        }
                    }
                }
                sm::Expr::Record { base, fields } => {
                    if let Some(base) = base {
                        visit(base, out);
                    }
                    for (key, value) in fields {
                        if class_expr::is_class_prop(key) {
                            out.retain(|(existing, _)| existing != key);
                            out.push((key.clone(), value.clone()));
                        }
                    }
                }
                sm::Expr::Literal {
                    value: Value::Object(fields),
                } => {
                    for (key, value) in fields {
                        if class_expr::is_class_prop(key) {
                            out.retain(|(existing, _)| existing != key);
                            out.push((
                                key.clone(),
                                sm::Expr::Literal {
                                    value: value.clone(),
                                },
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        visit(expr, &mut out);
        out
    }

    fn note_ordered_class_source(
        &mut self,
        source: &sm::Expr,
        scope: &Scope,
        instance: &sm::Instance,
        class_values: &mut BTreeMap<String, class_expr::ClassText>,
    ) {
        for (key, expr) in Self::class_exprs_in_ordered_source(source) {
            let mut class_budget = 1_024;
            let mut class_value = self.eval_class_text(&expr, scope, true, &mut class_budget);
            class_value.add_source(sm::CallerClassSource {
                instance: instance.id.clone(),
                prop: key.clone(),
                location: instance.location.clone(),
            });
            class_values.insert(key, class_value);
        }
    }

    fn note_runtime_class_entries(
        entries: &[(String, RuntimeValue)],
        instance: &sm::Instance,
        class_values: &mut BTreeMap<String, class_expr::ClassText>,
    ) {
        for (key, field) in entries {
            if !class_expr::is_class_prop(key) {
                continue;
            }
            match field {
                RuntimeValue::String(text) => {
                    let mut class_value = class_expr::ClassText::literal(text);
                    class_value.add_source(sm::CallerClassSource {
                        instance: instance.id.clone(),
                        prop: key.clone(),
                        location: instance.location.clone(),
                    });
                    class_values.insert(key.clone(), class_value);
                }
                RuntimeValue::Null | RuntimeValue::Undefined => {
                    class_values.remove(key);
                }
                _ => {
                    let mut class_value = class_expr::ClassText::unknown();
                    class_value.add_source(sm::CallerClassSource {
                        instance: instance.id.clone(),
                        prop: key.clone(),
                        location: instance.location.clone(),
                    });
                    class_values.insert(key.clone(), class_value);
                }
            }
        }
    }

    fn expand_instance(
        &mut self,
        instance: &sm::Instance,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        self.report.expanded_instances += 1;
        let target = self.components.get(instance.component.as_str()).copied();
        let mut props: BTreeMap<String, RuntimeValue> = BTreeMap::new();
        let mut prop_unproven: BTreeMap<String, String> = BTreeMap::new();
        let mut class_values: BTreeMap<String, class_expr::ClassText> = BTreeMap::new();
        let mut open_props = false;
        for source in &instance.prop_sources {
            let mut budget = 262_144;
            let record = self.eval_expr(source, scope, None, &mut budget);
            if record.known
                && let RuntimeValue::Object(object) = &record.value
            {
                let entries = Self::object_entries(&record.value).unwrap_or_default();
                self.note_ordered_class_source(source, scope, instance, &mut class_values);
                Self::note_runtime_class_entries(&entries, instance, &mut class_values);
                Self::note_open_object_class_keys(object, &mut class_values);
                for (key, field) in entries {
                    props.insert(key, field);
                }
                continue;
            }
            if let Some(fields) = self.unresolved_spread_fields(source, scope, &mut budget) {
                self.note_ordered_class_source(source, scope, instance, &mut class_values);
                for (key, field) in fields {
                    props.insert(
                        key,
                        if field.known {
                            field.value
                        } else {
                            RuntimeValue::Unknown
                        },
                    );
                }
            } else {
                open_props = true;
                for key in props.keys().cloned().collect::<Vec<_>>() {
                    props.insert(key, RuntimeValue::Unknown);
                }
                for class_value in class_values.values_mut() {
                    class_value.required.clear();
                    class_value.open = true;
                }
                if let Some(target) = target {
                    for slot in &target.slots {
                        if slot.kind == sm::SlotKind::Prop && !slot.name.starts_with("...") {
                            props.insert(slot.name.clone(), RuntimeValue::Unknown);
                        }
                    }
                }
            }
        }
        for (key, expr) in &instance.props {
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            if !value.known {
                prop_unproven.insert(key.clone(), self.unproven_detail(expr, scope, 0));
            }
            if class_expr::is_class_prop(key) {
                let mut class_budget = 1_024;
                let mut class_value = self.eval_class_text(expr, scope, true, &mut class_budget);
                class_value.add_source(sm::CallerClassSource {
                    instance: instance.id.clone(),
                    prop: key.clone(),
                    location: instance.location.clone(),
                });
                class_values.insert(key.clone(), class_value);
            }
            props.insert(
                key.clone(),
                if value.known {
                    value.value
                } else {
                    RuntimeValue::Unknown
                },
            );
        }
        if let Some(target) = target
            && !instance.children.is_empty()
        {
            let function_child = if instance.children.len() == 1 {
                match &instance.children[0] {
                    sm::Node::RenderFunction(function) => Some(function),
                    _ => None,
                }
            } else {
                None
            };
            let content = if let Some(function) = function_child {
                RuntimeValue::FunctionContent(Rc::new(FunctionContent {
                    parameters: function.parameters.clone(),
                    nodes: function.children.clone(),
                    scope: scope.clone(),
                }))
            } else {
                RuntimeValue::NodeContent(Rc::new(NodeContent {
                    nodes: instance.children.clone(),
                    scope: scope.clone(),
                    declaration_stack: stack.to_vec(),
                    route_outlet: None,
                }))
            };
            let accepts_children = target
                .slots
                .iter()
                .any(|slot| slot.name == "children" || slot.name.starts_with("..."));
            if accepts_children {
                props.insert("children".to_owned(), content);
            }
        }
        if target.is_none() {
            return vec![self.placeholder_with_subject(
                "Unresolved component",
                "component",
                &instance.location,
            )];
        }
        self.expand_component(
            &instance.component,
            ComponentProps {
                values: props,
                unproven: prop_unproven,
                class_values,
            },
            stack,
            ComponentExpansionContext {
                contexts: scope.contexts.clone(),
                open_props,
                viewport: scope.viewport,
                route_outlet: scope.route_outlet.clone(),
            },
        )
    }

    fn expand_text(&mut self, text: &sm::Text, scope: &Scope) -> Vec<sm::Node> {
        let mut out = Vec::new();
        let mut parts: Vec<sm::Expr> = Vec::new();
        let flush = |out: &mut Vec<sm::Node>, parts: &mut Vec<sm::Expr>| {
            if !parts.is_empty() {
                out.push(sm::Node::Text(sm::Text {
                    id: text.id.clone(),
                    parts: std::mem::take(parts),
                    location: text.location.clone(),
                }));
            }
        };
        for expr in &text.parts {
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            if value.known {
                match &value.value {
                    RuntimeValue::String(text_value) => {
                        parts.push(sm::Expr::Literal {
                            value: Value::String(text_value.clone()),
                        });
                        continue;
                    }
                    RuntimeValue::Number(number) => {
                        parts.push(sm::Expr::Literal {
                            value: Value::String(
                                runtime_string(&RuntimeValue::Number(*number)).unwrap_or_default(),
                            ),
                        });
                        continue;
                    }
                    RuntimeValue::NodeContent(content) => {
                        flush(&mut out, &mut parts);
                        out.extend(self.expand_content(content, &scope.contexts));
                        continue;
                    }
                    RuntimeValue::Bool(_) | RuntimeValue::Null | RuntimeValue::Undefined => {
                        continue;
                    }
                    RuntimeValue::Array(_)
                    | RuntimeValue::LocalArray(_)
                    | RuntimeValue::LocalMap(_)
                    | RuntimeValue::Object(_)
                    | RuntimeValue::FunctionContent(_)
                    | RuntimeValue::PureFunction(_) => {}
                    RuntimeValue::Unknown => {}
                }
            }
            if !value.known
                || matches!(
                    value.value,
                    RuntimeValue::Array(_)
                        | RuntimeValue::LocalArray(_)
                        | RuntimeValue::LocalMap(_)
                        | RuntimeValue::Object(_)
                )
            {
                flush(&mut out, &mut parts);
                let reason = if !value.known {
                    self.unproven_expr_reason(expr, scope)
                } else {
                    format!(
                        "{} - not drawable as text: evaluates to a composite value",
                        expr_label(expr)
                    )
                };
                out.push(self.placeholder_for_expr(reason, expr, &text.location));
            }
        }
        flush(&mut out, &mut parts);
        out
    }

    fn eval_ordered_element_class_text(
        &mut self,
        props: &BTreeMap<String, sm::Expr>,
        prop_sources: &[sm::Expr],
        scope: &Scope,
    ) -> Option<class_expr::ClassText> {
        let mut values: BTreeMap<String, class_expr::ClassText> = BTreeMap::new();
        for source in prop_sources {
            let extracted = Self::class_exprs_in_ordered_source(source);
            if extracted.is_empty() {
                let mut budget = 65_536;
                let value = self.eval_expr(source, scope, None, &mut budget);
                if value.known
                    && let RuntimeValue::Object(object) = &value.value
                {
                    for (key, field) in &object.fields {
                        if !class_expr::is_class_prop(key) {
                            continue;
                        }
                        match field {
                            RuntimeValue::String(text) => {
                                values.insert(key.clone(), class_expr::ClassText::literal(text));
                            }
                            RuntimeValue::Null | RuntimeValue::Undefined => {
                                values.remove(key);
                            }
                            _ => {
                                values.insert(key.clone(), class_expr::ClassText::unknown());
                            }
                        }
                    }
                    let key = "className";
                    if !object.fields.contains_key(key) && Self::object_can_carry_key(object, key) {
                        values.insert(key.to_owned(), class_expr::ClassText::unknown());
                    }
                } else if !value.known || matches!(value.value, RuntimeValue::Unknown) {
                    for class_value in values.values_mut() {
                        class_value.required.clear();
                        class_value.open = true;
                    }
                }
                continue;
            }
            for (key, expr) in extracted {
                let mut class_budget = 1_024;
                let value = self.eval_class_text(&expr, scope, true, &mut class_budget);
                values.insert(key, value);
            }
        }
        for name in ["className", "class"] {
            if let Some(expr) = props.get(name) {
                let mut budget = 1_024;
                let value = self.eval_class_text(expr, scope, true, &mut budget);
                values.insert(name.to_owned(), value);
            }
        }
        let mut class_text: Option<class_expr::ClassText> = None;
        for name in ["className", "class"] {
            if let Some(value) = values.get(name) {
                class_text = Some(match class_text {
                    None => value.clone(),
                    Some(previous) => previous
                        .concat(&class_expr::ClassText::literal(" "))
                        .concat(value),
                });
            }
        }
        class_text
    }

    fn expand_element_like(
        &mut self,
        input: ElementInput<'_>,
        scope: &Scope,
        stack: &[String],
    ) -> Vec<sm::Node> {
        let ElementInput {
            id,
            tag,
            role,
            role_provenance,
            module,
            package,
            prop_sources,
            props,
            class_evidence: input_class_evidence,
            style,
            unresolved_style,
            unmodeled_style,
            children,
            shadow_root,
            drawing,
            location,
        } = input;
        if Self::is_route_outlet_element(role, children)
            && let Some(route_outlet) = &scope.route_outlet
        {
            self.report.expanded_outlets += 1;
            route_outlet.consumed.set(true);
            return self.expand_layout_chain(
                &route_outlet.chain,
                scope.contexts.clone(),
                route_outlet.viewport,
                &route_outlet.target_location,
            );
        }
        let (mut resolved, attrs_closed) = self.evaluate_element_props(props, prop_sources, scope);
        let instance_id = format!("__dui-dom-instance/{}#{id}", self.next_dom_instance);
        self.next_dom_instance += 1;
        self.dom_facts.insert(
            instance_id.clone(),
            DomFacts {
                attrs_closed,
                style_complete: attrs_closed
                    && match resolved.get("style") {
                        None => true,
                        Some(RuntimeValue::Object(object)) => Self::complete_scalar_style(object),
                        _ => false,
                    },
                host: None,
            },
        );
        self.dom_instance_source_ids
            .insert(instance_id.clone(), id.to_owned());
        let class_text = self.eval_ordered_element_class_text(props, prop_sources, scope);
        if let Some(text) = &class_text
            && let Some(exact) = text.exact()
        {
            resolved.insert("className".to_owned(), RuntimeValue::String(exact));
        }
        let class_evidence = input_class_evidence.cloned().or_else(|| {
            class_text.as_ref().and_then(|text| {
                let evidence = text.evidence();
                (!evidence.closed || !evidence.classes.is_empty()).then_some(evidence)
            })
        });
        let children_prop = resolved.get("children").cloned();
        let expanded_children = if let Some(content) = &children_prop {
            match content {
                RuntimeValue::NodeContent(content) => self.expand_content(content, &scope.contexts),
                RuntimeValue::String(text) => vec![sm::Node::Text(sm::Text {
                    id: format!("{id}/children"),
                    parts: vec![sm::Expr::Literal {
                        value: Value::String(text.clone()),
                    }],
                    location: location.clone(),
                })],
                RuntimeValue::Number(number) => vec![sm::Node::Text(sm::Text {
                    id: format!("{id}/children"),
                    parts: vec![sm::Expr::Literal {
                        value: Value::String(
                            runtime_string(&RuntimeValue::Number(*number)).unwrap_or_default(),
                        ),
                    }],
                    location: location.clone(),
                })],
                _ => self.expand_nodes(children, scope, stack),
            }
        } else {
            self.expand_nodes(children, scope, stack)
        };
        let dynamic_style = resolved.get("style").and_then(|value| match value {
            RuntimeValue::Object(object) => Some(object.clone()),
            _ => None,
        });
        let mut resolved_style = self.rewrite_declarations(style, scope);
        let mut unresolved_style = unresolved_style.to_vec();
        let mut unmodeled_style = unmodeled_style.to_vec();
        if class_text.as_ref().and_then(|text| text.exact()).is_some() {
            unresolved_style.retain(|item| item.syntax != sm::StyleSyntax::Class);
        }
        let inline_css = resolved
            .get("data-dui-execution-inline-style")
            .and_then(|value| match value {
                RuntimeValue::String(css) => Some(dui_css::syntax::strip_css_comments(css)),
                _ => None,
            });
        if let Some(object) = dynamic_style.as_deref() {
            self.apply_runtime_style_object(
                &mut resolved_style,
                &mut unresolved_style,
                &mut unmodeled_style,
                object,
                inline_css.as_deref(),
                location,
            );
        }
        let expanded_shadow_root = shadow_root.map(|root| {
            Box::new(sm::ShadowRoot {
                children: root
                    .children
                    .as_ref()
                    .map(|children| self.expand_nodes(children, scope, stack)),
                ..root.clone()
            })
        });
        vec![sm::Node::Element(sm::Element {
            prop_sources: vec![],
            id: instance_id,
            tag: tag.to_owned(),
            role,
            role_provenance: role_provenance.cloned().map(Box::new),
            module,
            package,
            props: Self::props_model(resolved),
            class_evidence,
            style: resolved_style,
            unresolved_style,
            unmodeled_style,
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: drawing.cloned().map(Box::new),
            control: None,
            symbol: None,
            particles: None,
            children: expanded_children,
            shadow_root: expanded_shadow_root,
            location: location.clone(),
        })]
    }

    fn record_edge_targets(&mut self, from: &str, scope: &Scope) {
        let Some(edge_ids) = self.edge_ids_by_from.get(from).cloned() else {
            return;
        };
        for edge_id in edge_ids {
            let Some(expr) = self.edge_targets_by_id.get(&edge_id).copied() else {
                continue;
            };
            let mut budget = 262_144;
            let value = self.eval_expr(expr, scope, None, &mut budget);
            let value = if value.known {
                runtime_json(&value.value)
            } else {
                None
            };
            self.edge_target_values
                .entry(edge_id)
                .or_default()
                .push(value);
        }
    }

    fn expand_node(&mut self, node: &sm::Node, scope: &Scope, stack: &[String]) -> Vec<sm::Node> {
        self.record_edge_targets(node.id(), scope);
        match node {
            sm::Node::Fragment(fragment) => {
                let mut inner = scope.clone();
                if let Some(provides) = &fragment.provides {
                    if self.static_expansion
                        && let Some((host, _)) = provides
                            .context
                            .strip_prefix("default-host:")
                            .and_then(|s| s.split_once(':'))
                        && let sm::Expr::Object { properties } = &provides.value
                        && let [sm::Node::Element(source)] = fragment.children.as_slice()
                        && source.module.is_some()
                    {
                        let nodes = self.expand_nodes(&fragment.children, scope, stack);
                        if let [sm::Node::Element(element)] = nodes.as_slice()
                            && !properties.is_empty()
                            && properties.values().all(|expr| {
                                let value = self.eval_expr(expr, scope, None, &mut 262_144);
                                value.known
                                    && matches!(
                                        value.value,
                                        RuntimeValue::Undefined | RuntimeValue::Bool(false)
                                    )
                            })
                            && let Some(facts) = self.dom_facts.get_mut(&element.id)
                            && facts.attrs_closed
                        {
                            facts.host = Some(host.to_owned());
                        }
                        return nodes;
                    }
                    if self.static_expansion
                        && let Some((part, rule)) = provides
                            .context
                            .strip_prefix("selection:")
                            .and_then(|name| name.split_once(':'))
                    {
                        return self.expand_selection(part, rule, fragment, scope, stack);
                    }
                    let mut budget = 262_144;
                    let value = self.eval_expr(&provides.value, scope, None, &mut budget);
                    let mut contexts = scope
                        .contexts
                        .as_ref()
                        .map(|values| (**values).clone())
                        .unwrap_or_default();
                    contexts.insert(provides.context.clone(), value);
                    inner.contexts = Some(Rc::new(contexts));
                }
                self.expand_nodes(&fragment.children, &inner, stack)
            }
            sm::Node::Element(element) => {
                let mut nodes = self.expand_element_like(
                    ElementInput {
                        id: &element.id,
                        tag: &element.tag,
                        role: element.role,
                        role_provenance: element.role_provenance.as_deref(),
                        module: element.module.clone(),
                        package: element.package.clone(),
                        prop_sources: &element.prop_sources,
                        props: &element.props,
                        class_evidence: element.class_evidence.as_ref(),
                        style: &element.style,
                        unresolved_style: &element.unresolved_style,
                        unmodeled_style: &element.unmodeled_style,
                        // The content of a control is expanded with its slots.
                        children: match element.control {
                            Some(_) => &[],
                            None => &element.children,
                        },
                        shadow_root: element.shadow_root.as_deref(),
                        drawing: element.drawing.as_deref(),
                        location: &element.location,
                    },
                    scope,
                    stack,
                );
                self.carry_native_facts(element, &mut nodes, scope, stack);
                nodes
            }
            sm::Node::Layer(layer) => {
                let children = self.expand_nodes(&layer.children, scope, stack);
                let child = self.single_child(children, &layer.location);
                vec![sm::Node::Layer(sm::Layer {
                    id: layer.id.clone(),
                    style: self.rewrite_declarations(&layer.style, scope),
                    from: layer.from.clone(),
                    children: vec![child],
                    location: layer.location.clone(),
                })]
            }
            sm::Node::Instance(instance) => self.expand_instance(instance, scope, stack),
            sm::Node::Text(text) => self.expand_text(text, scope),
            sm::Node::Branch(branch) => {
                self.report.expanded_branches += 1;
                let mut budget = 262_144;
                let value = self.eval_expr(&branch.on, scope, None, &mut budget);
                if !value.known {
                    let reason = self.unproven_expr_reason(&branch.on, scope);
                    return vec![self.placeholder_for_expr(reason, &branch.on, &branch.location)];
                }
                let arm_index = branch.arms.iter().position(|arm| match &arm.when {
                    sm::Match::Otherwise => true,
                    sm::Match::Equals(expected) => same_json(&value.value, &json_runtime(expected)),
                    sm::Match::Truthy(expected) => truthy(&value.value) == *expected,
                });
                let result = arm_index
                    .map(|index| self.expand_nodes(&branch.arms[index].children, scope, stack))
                    .unwrap_or_default();
                if let Some(route_outlet) = &scope.route_outlet
                    && !route_outlet.consumed.get()
                    && branch.arms.iter().enumerate().any(|(index, arm)| {
                        Some(index) != arm_index
                            && self.nodes_contain_route_outlet(&arm.children, scope, route_outlet)
                    })
                {
                    route_outlet.skipped_by_branch.set(true);
                }
                result
            }
            sm::Node::List(list) => {
                self.report.expanded_lists += 1;
                let mut budget = 262_144;
                let value = self.eval_expr(&list.source, scope, Some(200), &mut budget);
                if !value.known {
                    let reason = self.unproven_expr_reason(&list.source, scope);
                    return vec![self.placeholder_for_expr(reason, &list.source, &list.location)];
                }
                let Some(items) = array_items(&value.value) else {
                    let reason = format!(
                        "{} - not expandable as a list: evaluates to a non-array value",
                        expr_label(&list.source)
                    );
                    return vec![self.placeholder_for_expr(reason, &list.source, &list.location)];
                };
                let mut out = Vec::new();
                for item in items.iter().take(200) {
                    let mut nested = scope.clone();
                    nested.items.insert(list.id.clone(), item.clone());
                    out.extend(self.expand_nodes(&list.children, &nested, stack));
                }
                out
            }
            sm::Node::Outlet(outlet) => {
                self.report.expanded_outlets += 1;
                let Some(value) = scope.slots.get(&outlet.slot) else {
                    return Vec::new();
                };
                if let RuntimeValue::NodeContent(content) = value {
                    self.expand_content(content, &scope.contexts)
                } else {
                    Vec::new()
                }
            }
            sm::Node::RenderFunction(_) => {
                vec![self.placeholder_with_subject(
                    "render function value",
                    "render",
                    node.location(),
                )]
            }
            sm::Node::Invoke(invoke) => {
                self.report.expanded_invocations += 1;
                let mut budget = 262_144;
                let callee = self.eval_expr(&invoke.callee, scope, None, &mut budget);
                if callee.known
                    && scope.pure_depth < 24
                    && let RuntimeValue::PureFunction(function) = &callee.value
                {
                    let function = function.clone();
                    let arguments: Vec<_> = invoke
                        .arguments
                        .iter()
                        .map(|argument| self.eval_expr(argument, scope, None, &mut budget))
                        .collect();
                    let mut nested = function.scope.clone();
                    nested.contexts = scope.contexts.clone();
                    nested.viewport = scope.viewport.or(nested.viewport);
                    nested.pure_depth = scope.pure_depth + 1;
                    nested.runtime_location = Some(invoke.location.clone());
                    let arguments: Vec<Option<Eval>> = arguments.into_iter().map(Some).collect();
                    Self::bind_pure_parameters(&mut nested, &function.parameters, &arguments);
                    let result = self.eval_expr(&function.body, &nested, None, &mut budget);
                    if !result.known {
                        return vec![self.placeholder_for_expr(
                            format!(
                                "{} - not expandable: pure function result is unproven",
                                expr_label(&invoke.callee)
                            ),
                            &invoke.callee,
                            &invoke.location,
                        )];
                    }
                    return match &result.value {
                        RuntimeValue::String(_) | RuntimeValue::Number(_) => {
                            let Some(text) = runtime_string(&result.value) else {
                                return Vec::new();
                            };
                            vec![sm::Node::Text(sm::Text {
                                id: format!("{}.0", invoke.id),
                                parts: vec![sm::Expr::Literal { value: text.into() }],
                                location: invoke.location.clone(),
                            })]
                        }
                        RuntimeValue::Null | RuntimeValue::Undefined | RuntimeValue::Bool(_) => {
                            Vec::new()
                        }
                        RuntimeValue::NodeContent(content) => {
                            self.expand_content(content, &scope.contexts)
                        }
                        RuntimeValue::Object(_) if as_runtime_element(&result.value).is_some() => {
                            self.expand_runtime_element(&result.value, &nested, stack)
                        }
                        _ => vec![self.placeholder_for_expr(
                            format!(
                                "{} - not expandable: pure function result is not renderable",
                                expr_label(&invoke.callee)
                            ),
                            &invoke.callee,
                            &invoke.location,
                        )],
                    };
                }
                let callable = if callee.known {
                    match &callee.value {
                        RuntimeValue::FunctionContent(function) => Some((**function).clone()),
                        _ => as_function_content(&callee.value, scope),
                    }
                } else {
                    None
                };
                let Some(callable) = callable else {
                    let reason = if callee.known {
                        format!(
                            "{} - not expandable: evaluates to a non-callable value",
                            expr_label(&invoke.callee)
                        )
                    } else {
                        self.unproven_expr_reason(&invoke.callee, scope)
                    };
                    return vec![self.placeholder_for_expr(
                        reason,
                        &invoke.callee,
                        &invoke.location,
                    )];
                };
                let arguments: Vec<_> = invoke
                    .arguments
                    .iter()
                    .map(|argument| self.eval_expr(argument, scope, None, &mut budget))
                    .collect();
                let mut nested = callable.scope.clone();
                nested.contexts = scope.contexts.clone();
                let arguments: Vec<Option<Eval>> = arguments.into_iter().map(Some).collect();
                Self::bind_pure_parameters(&mut nested, &callable.parameters, &arguments);
                self.expand_nodes(&callable.nodes, &nested, stack)
            }
            sm::Node::CreateElement(create) => {
                let mut budget = 262_144;
                let tag_value = self.eval_expr(&create.tag, scope, None, &mut budget);
                if create.render_delegate {
                    if tag_value.known
                        && let RuntimeValue::NodeContent(content) = &tag_value.value
                    {
                        let (delegated, delegated_attrs_closed) =
                            self.evaluate_element_props(&create.props, &[], scope);
                        let class_unproven = create.props.get("className").is_some_and(|expr| {
                            let mut budget = 262_144;
                            !self.eval_expr(expr, scope, None, &mut budget).known
                        });
                        let content = content.clone();
                        return self
                            .expand_content(&content, &scope.contexts)
                            .into_iter()
                            .map(|node| {
                                self.merge_delegated_node(
                                    node,
                                    &delegated,
                                    &scope.contexts,
                                    class_unproven,
                                    delegated_attrs_closed,
                                )
                            })
                            .collect();
                    }
                    let reason = if tag_value.known {
                        "useRender render value does not evaluate to an element".to_owned()
                    } else {
                        self.unproven_expr_reason(&create.tag, scope)
                    };
                    return vec![self.placeholder_for_expr(reason, &create.tag, &create.location)];
                }
                let tag = if tag_value.known {
                    runtime_string(&tag_value.value)
                } else {
                    None
                };
                let valid = tag.as_deref().is_some_and(|tag| {
                    matches!(
                        tag,
                        "html"
                            | "head"
                            | "body"
                            | "main"
                            | "section"
                            | "article"
                            | "header"
                            | "footer"
                            | "nav"
                            | "aside"
                            | "div"
                            | "span"
                            | "blockquote"
                            | "details"
                            | "summary"
                            | "strong"
                            | "em"
                            | "i"
                            | "time"
                            | "sup"
                            | "sub"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                            | "p"
                            | "code"
                            | "pre"
                            | "a"
                            | "button"
                            | "label"
                            | "input"
                            | "textarea"
                            | "select"
                            | "option"
                            | "progress"
                            | "meter"
                            | "ul"
                            | "ol"
                            | "li"
                            | "dl"
                            | "dt"
                            | "dd"
                            | "small"
                            | "form"
                            | "output"
                            | "dialog"
                            | "table"
                            | "caption"
                            | "thead"
                            | "tbody"
                            | "tfoot"
                            | "tr"
                            | "th"
                            | "td"
                            | "br"
                            | "hr"
                            | "figure"
                            | "figcaption"
                            | "img"
                    )
                });
                let Some(tag) = tag.filter(|_| valid) else {
                    let reason = if tag_value.known {
                        format!(
                            "{} - not expandable: does not evaluate to a supported intrinsic tag",
                            expr_label(&create.tag)
                        )
                    } else {
                        self.unproven_expr_reason(&create.tag, scope)
                    };
                    return vec![self.placeholder_for_expr(reason, &create.tag, &create.location)];
                };
                self.expand_element_like(
                    ElementInput {
                        id: &create.id,
                        tag: &tag,
                        role: None,
                        role_provenance: None,
                        module: None,
                        package: None,
                        prop_sources: &[],
                        props: &create.props,
                        class_evidence: None,
                        style: &[],
                        unresolved_style: &[],
                        unmodeled_style: &[],
                        children: &create.children,
                        shadow_root: None,
                        drawing: None,
                        location: &create.location,
                    },
                    scope,
                    stack,
                )
            }
            sm::Node::Placeholder(placeholder) => {
                self.count_placeholder(&placeholder.reason);
                let mut placeholder = placeholder.clone();
                if placeholder.subject.is_none() {
                    placeholder.subject = Some("placeholder".to_owned());
                }
                vec![sm::Node::Placeholder(placeholder)]
            }
        }
    }
}

fn assign_expanded_ids(
    root: &mut sm::Node,
    component: &str,
    dom_instance_source_ids: &BTreeMap<String, String>,
    raw_dom_facts: &BTreeMap<String, DomFacts>,
    sources: &mut Vec<(String, String)>,
) -> (BTreeMap<String, String>, BTreeMap<String, DomFacts>) {
    struct RenumberState<'a> {
        component: &'a str,
        counter: usize,
        used: BTreeSet<String>,
        mapping: BTreeMap<String, String>,
        dom_instance_source_ids: &'a BTreeMap<String, String>,
        raw_dom_facts: &'a BTreeMap<String, DomFacts>,
        dom_facts: BTreeMap<String, DomFacts>,
        sources: &'a mut Vec<(String, String)>,
    }
    impl RenumberState<'_> {
        fn visit(&mut self, node: &mut sm::Node) {
            let old = node.id().to_owned();
            let mut candidate = format!("dui-expand/{}/{}", self.component, self.counter);
            while self.used.contains(&candidate) {
                self.counter += 1;
                candidate = format!("dui-expand/{}/{}", self.component, self.counter);
            }
            self.counter += 1;
            self.used.insert(candidate.clone());
            let source_id = self
                .dom_instance_source_ids
                .get(&old)
                .map(String::as_str)
                .unwrap_or(&old);
            self.mapping
                .entry(source_id.to_owned())
                .or_insert_with(|| candidate.clone());
            self.sources.push((candidate.clone(), source_id.to_owned()));
            if let Some(facts) = self.raw_dom_facts.get(&old) {
                self.dom_facts.insert(candidate.clone(), facts.clone());
            }
            let children: Vec<&mut sm::Node> = match node {
                sm::Node::Element(node) => {
                    node.id = candidate;
                    let mut children: Vec<&mut sm::Node> = node.children.iter_mut().collect();
                    if let Some(shadow_root) = &mut node.shadow_root
                        && let Some(shadow_children) = &mut shadow_root.children
                    {
                        children.extend(shadow_children.iter_mut());
                    }
                    children
                }
                sm::Node::Layer(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Text(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::Placeholder(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::Fragment(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Instance(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Branch(node) => {
                    node.id = candidate;
                    node.arms
                        .iter_mut()
                        .flat_map(|arm| arm.children.iter_mut())
                        .collect()
                }
                sm::Node::List(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Outlet(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::RenderFunction(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
                sm::Node::Invoke(node) => {
                    node.id = candidate;
                    Vec::new()
                }
                sm::Node::CreateElement(node) => {
                    node.id = candidate;
                    node.children.iter_mut().collect()
                }
            };
            for child in children {
                self.visit(child);
            }
        }
    }
    let mut state = RenumberState {
        component,
        counter: 0,
        used: BTreeSet::new(),
        mapping: BTreeMap::new(),
        dom_instance_source_ids,
        raw_dom_facts,
        dom_facts: BTreeMap::new(),
        sources,
    };
    state.visit(root);
    let mapping = state.mapping;
    let dom_facts = state.dom_facts;

    fn remap_shadow_references(node: &mut sm::Node, mapping: &BTreeMap<String, String>) {
        if let sm::Node::Element(element) = node
            && let Some(shadow_root) = &mut element.shadow_root
        {
            if let Some(slots) = &mut shadow_root.slots {
                for slot in slots {
                    if let Some(mapped) = mapping.get(&slot.slot) {
                        slot.slot = mapped.clone();
                    }
                    for assigned in &mut slot.assigned {
                        if let Some(node_id) = &mut assigned.node
                            && let Some(mapped) = mapping.get(node_id)
                        {
                            *node_id = mapped.clone();
                        }
                    }
                }
            }
            if let Some(sheets) = &mut shadow_root.style_sheets {
                for sheet in sheets {
                    if let Some(owner) = &mut sheet.owner
                        && let Some(mapped) = mapping.get(owner)
                    {
                        *owner = mapped.clone();
                    }
                }
            }
            if let Some(children) = &mut shadow_root.children {
                for child in children {
                    remap_shadow_references(child, mapping);
                }
            }
        }
        for child in node.children_mut() {
            remap_shadow_references(child, mapping);
        }
    }
    remap_shadow_references(root, &mapping);
    (mapping, dom_facts)
}

fn count_style_value_refinements(value: &sm::StyleValue) -> u64 {
    match value {
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => 0,
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_ref()
            .map_or(0, |resolved| count_style_value_refinements(resolved)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_ref()
            .map_or(0, |value| 1 + count_style_value_refinements(value)),
    }
}

/// Remove best-effort refinements from one style value. The unresolved envelope and its
/// source text/reason stay intact; only the value a renderer might mistake for a fact is
/// elided.
fn strip_style_value_refinements(value: &mut sm::StyleValue) -> u64 {
    match value {
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => 0,
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_mut()
            .map_or(0, |resolved| strip_style_value_refinements(resolved)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .take()
            .map_or(0, |value| 1 + count_style_value_refinements(&value)),
    }
}

fn strip_declaration_refinements(declarations: &mut [sm::StyleDeclaration]) -> u64 {
    declarations
        .iter_mut()
        .map(|declaration| strip_style_value_refinements(&mut declaration.value))
        .sum()
}

fn strip_node_refinements(node: &mut sm::Node) -> u64 {
    let mut removed = 0;
    match node {
        sm::Node::Fragment(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Element(node) => {
            removed += strip_declaration_refinements(&mut node.style);
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Layer(node) => {
            removed += strip_declaration_refinements(&mut node.style);
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Instance(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Text(_) => {}
        sm::Node::Branch(node) => {
            for arm in &mut node.arms {
                for child in &mut arm.children {
                    removed += strip_node_refinements(child);
                }
            }
        }
        sm::Node::List(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Outlet(_) => {}
        sm::Node::RenderFunction(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Invoke(_) => {}
        sm::Node::CreateElement(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Placeholder(_) => {}
    }
    removed
}

/// Apply the renderer drawability policy to every style value carried by the expanded
/// artifact. Resolved values remain available. Unresolved values remain unresolved, but
/// never carry their best-effort refinement into a renderer.
fn strip_model_refinements(model: &mut sm::SourceModel) -> u64 {
    let mut removed = 0;
    for component in &mut model.components {
        removed += strip_node_refinements(&mut component.root);
    }
    if let Some(document_style) = &mut model.document_style {
        for declarations in document_style.display_classes.values_mut() {
            for class in declarations {
                removed += strip_style_value_refinements(&mut class.declaration.value);
            }
        }
        if let Some(root) = &mut document_style.root {
            removed += strip_declaration_refinements(&mut root.style);
        }
        if let Some(body) = &mut document_style.body {
            removed += strip_declaration_refinements(&mut body.style);
        }
    }
    for motion in &mut model.motion {
        removed += strip_style_value_refinements(&mut motion.from);
        removed += strip_style_value_refinements(&mut motion.to);
        if let Some(sm::ReducedMotion::Replacement { value }) = &mut motion.reduced_motion {
            removed += strip_style_value_refinements(value);
        }
    }
    for token in &mut model.tokens {
        removed += strip_style_value_refinements(&mut token.value);
        for value in token.modes.values_mut() {
            removed += strip_style_value_refinements(value);
        }
    }
    removed
}

fn viewport_length_px(
    length: &sm::Length,
    viewport: Option<Viewport>,
    initial_font_size: f64,
    font_size: f64,
) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp => Some(length.value),
        sm::LengthUnit::Rem => Some(length.value * initial_font_size),
        sm::LengthUnit::Em | sm::LengthUnit::Sp => Some(length.value * font_size),
        sm::LengthUnit::Percent => Some(length.value * font_size / 100.0),
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            viewport.map(|viewport| length.value * viewport.width / 100.0)
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            viewport
                .and_then(|viewport| viewport.height)
                .map(|height| length.value * height / 100.0)
        }
        sm::LengthUnit::Vmin => viewport.map(|viewport| {
            let height = viewport.height.unwrap_or(viewport.width);
            length.value * viewport.width.min(height) / 100.0
        }),
        sm::LengthUnit::Vmax => viewport.map(|viewport| {
            let height = viewport.height.unwrap_or(viewport.width);
            length.value * viewport.width.max(height) / 100.0
        }),
        // Element font metrics and query-container geometry are only available in layout.
        // A document condition using one of these units cannot be proven during expansion.
        sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => None,
    }
}

fn document_condition_matches(
    condition: Option<&sm::Condition>,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if condition.interaction.is_some()
        || condition.color_scheme.is_some()
        || condition.expr.is_some()
        || condition.equals.is_some()
    {
        return false;
    }
    let Some(viewport) = viewport else {
        return condition.min_width.is_none() && condition.max_width.is_none();
    };
    if let Some(min) = &condition.min_width {
        let Some(px) =
            viewport_length_px(min, Some(viewport), initial_font_size, initial_font_size)
        else {
            return false;
        };
        if viewport.width < px {
            return false;
        }
    }
    if let Some(max) = &condition.max_width {
        let Some(px) =
            viewport_length_px(max, Some(viewport), initial_font_size, initial_font_size)
        else {
            return false;
        };
        if viewport.width > px {
            return false;
        }
    }
    true
}

fn root_font_value_px(
    value: &sm::StyleValue,
    viewport: Option<Viewport>,
    initial_font_size: f64,
    depth: usize,
) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    match value {
        sm::StyleValue::Length { value, unit } => viewport_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            viewport,
            initial_font_size,
            initial_font_size,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let font = initial_font_size;
            let min = viewport_length_px(min, viewport, initial_font_size, font)?;
            let preferred = viewport_length_px(preferred, viewport, initial_font_size, font)?;
            let max = viewport_length_px(max, viewport, initial_font_size, font)?;
            Some(preferred.clamp(min, max))
        }
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| root_font_value_px(value, viewport, initial_font_size, depth + 1)),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => None,
    }
}

/// Select the effective root font size represented by documentStyle for one viewport.
/// Declarations are already emitted in cascade order, so every applicable proven value
/// replaces the previous one. An applicable unresolved or untranslatable winner blocks the
/// proof rather than revealing a lower value that cannot win.
fn proven_document_root_font_size(
    model: &sm::SourceModel,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<f64> {
    let root = model.document_style.as_ref()?.root.as_ref()?;
    let mut selected = None;
    for declaration in root
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::FontSize)
    {
        if !document_condition_matches(declaration.when.as_ref(), viewport, initial_font_size) {
            continue;
        }
        selected = root_font_value_px(&declaration.value, viewport, initial_font_size, 0);
    }
    selected.filter(|value| value.is_finite() && *value > 0.0)
}

fn document_color_scheme_value(value: &sm::StyleValue, depth: usize) -> Option<sm::ColorScheme> {
    if depth > 8 {
        return None;
    }
    match value {
        sm::StyleValue::Keyword { value } if value == "light" => Some(sm::ColorScheme::Light),
        sm::StyleValue::Keyword { value } if value == "dark" => Some(sm::ColorScheme::Dark),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| document_color_scheme_value(value, depth + 1)),
        _ => None,
    }
}

/// Select the document colour scheme proven by root `colorScheme` declarations.
/// Theme-dependent overlay declarations are inputs to that state, not evidence of the
/// document default, so conditions involving a colour scheme never prove this value.
/// An applicable unresolved, `normal`, or untranslatable winner blocks the proof rather
/// than revealing a lower declaration that cannot win.
fn proven_document_color_scheme(
    model: &sm::SourceModel,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<sm::ColorScheme> {
    let root = model.document_style.as_ref()?.root.as_ref()?;
    let mut selected = None;
    for declaration in root
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::ColorScheme)
    {
        if !document_condition_matches(declaration.when.as_ref(), viewport, initial_font_size) {
            continue;
        }
        selected = document_color_scheme_value(&declaration.value, 0);
    }
    selected
}

/// The scheme that the decided style of the `html` element names (CSS Color Adjustment 1
/// §2.2). The canvas and the document's own colors follow it.
fn html_color_scheme(
    output: &sm::SourceModel,
    viewport: Option<Viewport>,
) -> Option<sm::ColorScheme> {
    output.components.iter().find_map(|component| {
        let sm::Node::Element(root) = &component.root else {
            return None;
        };
        if !root.tag.eq_ignore_ascii_case("html") {
            return None;
        }
        let declaration = root
            .style
            .iter()
            .rfind(|declaration| declaration.property == sm::StyleProperty::ColorScheme)?;
        let sm::StyleValue::Keyword { value } = &declaration.value else {
            return None;
        };
        if declaration.when.is_some() {
            return None;
        }
        let named = |name: &str| value.split_ascii_whitespace().any(|part| part == name);
        match (named("light"), named("dark")) {
            (true, true) => viewport?.media.prefers_color_scheme,
            (false, true) => Some(sm::ColorScheme::Dark),
            (true, false) => Some(sm::ColorScheme::Light),
            (false, false) => None,
        }
    })
}

fn count_reason(counts: &mut BTreeMap<String, u64>, reason: &str) {
    *counts.entry(reason.to_owned()).or_insert(0) += 1;
}

fn count_unresolved_declarations(
    declarations: &[sm::StyleDeclaration],
    counts: &mut BTreeMap<String, u64>,
) {
    for declaration in declarations {
        if let sm::StyleValue::Unresolved { reason, .. } = &declaration.value {
            count_reason(counts, reason);
        }
    }
}

fn count_node_drawability(
    node: &sm::Node,
    declarations: &mut BTreeMap<String, u64>,
    unmapped: &mut BTreeMap<String, u64>,
) {
    match node {
        sm::Node::Fragment(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Element(node) => {
            count_unresolved_declarations(&node.style, declarations);
            for entry in &node.unresolved_style {
                count_reason(unmapped, &entry.reason);
            }
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Layer(node) => {
            count_unresolved_declarations(&node.style, declarations);
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Instance(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Text(_) => {}
        sm::Node::Branch(node) => {
            for arm in &node.arms {
                for child in &arm.children {
                    count_node_drawability(child, declarations, unmapped);
                }
            }
        }
        sm::Node::List(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Outlet(_) => {}
        sm::Node::RenderFunction(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Invoke(_) => {}
        sm::Node::CreateElement(node) => {
            for child in &node.children {
                count_node_drawability(child, declarations, unmapped);
            }
        }
        sm::Node::Placeholder(_) => {}
    }
}

fn model_drawability_counts(
    model: &sm::SourceModel,
) -> (BTreeMap<String, u64>, BTreeMap<String, u64>) {
    let mut declarations = BTreeMap::new();
    let mut unmapped = BTreeMap::new();
    for component in &model.components {
        count_node_drawability(&component.root, &mut declarations, &mut unmapped);
    }
    if let Some(document_style) = &model.document_style {
        for classes in document_style.display_classes.values() {
            for class in classes {
                count_unresolved_declarations(
                    std::slice::from_ref(&class.declaration),
                    &mut declarations,
                );
            }
        }
        if let Some(root) = &document_style.root {
            count_unresolved_declarations(&root.style, &mut declarations);
        }
        if let Some(body) = &document_style.body {
            count_unresolved_declarations(&body.style, &mut declarations);
        }
    }
    (declarations, unmapped)
}

/// A proven literal equality condition is no longer conditional: a matching equality
/// constraint simplifies away, and a mismatching one proves the declaration never applies.
/// Instance expansion binds variant choices at every use site, but some declarations reach
/// the final tree through paths that never re-evaluate the bound condition. Normalizing here
/// keeps the output honest either way: unproven (non-literal) conditions stay explicit.
fn simplify_proven_equality_conditions(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            element.style.retain_mut(|declaration| {
                let mut drop = false;
                if let Some(when) = &mut declaration.when
                    && let (Some(sm::Expr::Literal { value }), Some(equals)) =
                        (&when.expr, &when.equals)
                {
                    if value == equals {
                        when.expr = None;
                        when.equals = None;
                        if when.min_width.is_none()
                            && when.max_width.is_none()
                            && when.interaction.is_none()
                            && when.color_scheme.is_none()
                        {
                            declaration.when = None;
                        }
                    } else {
                        drop = true;
                    }
                }
                !drop
            });
            for child in &mut element.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Layer(layer) => {
            for child in &mut layer.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Instance(instance) => {
            for child in &mut instance.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Branch(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.children {
                    simplify_proven_equality_conditions(child);
                }
            }
        }
        sm::Node::List(list) => {
            for child in &mut list.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::RenderFunction(function) => {
            for child in &mut function.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::CreateElement(create) => {
            for child in &mut create.children {
                simplify_proven_equality_conditions(child);
            }
        }
        sm::Node::Text(_)
        | sm::Node::Outlet(_)
        | sm::Node::Invoke(_)
        | sm::Node::Placeholder(_) => {}
    }
}

fn expanded_edge_target(values: &[Option<Value>]) -> sm::Expr {
    if let Some(first) = values.first()
        && first.is_some()
        && values.iter().all(|value| value == first)
        && let Some(value) = first
    {
        return sm::Expr::Literal {
            value: value.clone(),
        };
    }
    sm::Expr::Opaque {
        text: "unproven edge target".into(),
        reads: vec![],
    }
}

/// Expand `options.component` inside a schema-v1 model. The source model is not mutated;
/// the returned model keeps every source fact, while the target root is a plain
/// element/text/layer/placeholder tree suitable for renderers that implement only those
/// node kinds.
/// An empty unresolved CSS text is schema-invalid evidence. It arises from valid-but-empty
/// inputs such as whitespace-only custom property values. The value is unknown, never wrong:
/// drop the entry rather than emitting invalid evidence or failing the expansion.
fn drop_empty_unresolved_values(node: &mut sm::Node) {
    match node {
        sm::Node::Element(element) => {
            element.style.retain(|entry| {
                !matches!(
                    &entry.value,
                    sm::StyleValue::Unresolved { text, .. } if text.trim().is_empty()
                )
            });
            for child in &mut element.children {
                drop_empty_unresolved_values(child);
            }
        }
        sm::Node::Fragment(fragment) => {
            for child in &mut fragment.children {
                drop_empty_unresolved_values(child);
            }
        }
        _ => {}
    }
}

/// Resolve ordered CSS input only for the selected HTML file. Executed stylesheets
/// may subsequently replace this table. No path is opened during expansion.
pub fn select_page_styles(model: &mut sm::SourceModel, component: &str) -> Result<(), ExpandError> {
    let Some(document) = &mut model.document_style else {
        return Ok(());
    };
    let Some(pages) = document.page_styles.take() else {
        return Ok(());
    };
    if model.built_css_cascade.is_some() {
        return Err(error("page styles conflict with a shared cascade"));
    }
    let file = &model
        .components
        .iter()
        .find(|c| c.id == component)
        .ok_or_else(|| error("page style target is missing"))?
        .location
        .file;
    let mut groups = pages
        .groups
        .into_iter()
        .filter(|g| g.documents.contains(file));
    let group = groups
        .next()
        .ok_or_else(|| error("document stylesheet ownership is missing"))?;
    if groups.next().is_some() || group.order.len() > sm::PageStyles::MAX_SHEETS {
        return Err(error("ambiguous or oversized document stylesheet sequence"));
    }
    let mut remaining = sm::PageStyles::MAX_BYTES;
    let mut sheets = Vec::new();
    for index in group.order {
        let source = pages
            .sources
            .get(index)
            .ok_or_else(|| error("unknown page stylesheet"))?;
        remaining = remaining
            .checked_sub(source.css.len())
            .ok_or_else(|| error("page stylesheet budget exceeded"))?;
        let parsed =
            dui_css::StylesheetFile::parse(&source.file, source.css.clone()).map_err(error)?;
        let sheet = match source.offset {
            Some(offset) => {
                if offset.line == 0
                    || offset.column == 0
                    || u32::try_from(source.css.len())
                        .ok()
                        .and_then(|len| offset.byte.checked_add(len))
                        .is_none()
                {
                    return Err(error("invalid page stylesheet offset"));
                }
                dui_css::OffsetStylesheetFile::new(parsed, offset.byte, offset.line, offset.column)
            }
            None => dui_css::OffsetStylesheetFile::unshifted(parsed),
        };
        sheets.push(sheet);
    }
    let inputs = sheets
        .iter()
        .enumerate()
        .map(|(i, file)| dui_css::IndependentStylesheet {
            file,
            order_tied: false,
            order_group: i as u32,
        })
        .collect::<Vec<_>>();
    let parsed_table = dui_css::parse_independent_files(&inputs);
    // Parse-time drops are correct per CSS Syntax but never silent: expansion input
    // diagnostics are carried into the expansion output unchanged.
    model.diagnostics.extend(parsed_table.drops.iter().cloned());
    let mut table = parsed_table.model;
    table.unknown_sheets = group.unknown_sheets;
    if !sheets.is_empty() || !table.unknown_sheets.is_empty() {
        model.built_css_cascade = Some(table);
    }
    document.font_faces = group.font_faces;
    document.external_stylesheets = group.external_stylesheets;
    if *document == sm::DocumentStyle::default() {
        model.document_style = None;
    }
    Ok(())
}

pub fn expand_model(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
) -> Result<ExpandedModel, ExpandError> {
    expand_model_inner(model, requested_options, false, &motion::Marks::default())
}

/// Expand the current DOM for layout feedback only. A pending intersection
/// callback cannot have changed the attributes used to calculate its own
/// first entry. Keep actual matching animations and time-dependent guards.
/// Never publish this intermediate model as a settled expansion.
pub fn expand_for_layout_feedback(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
) -> Result<ExpandedModel, ExpandError> {
    expand_model_inner(model, requested_options, true, &motion::Marks::default())
}

fn component_already_composes_layout_chain(
    model: &sm::SourceModel,
    component_id: &str,
    chain: &[String],
) -> bool {
    let Some(component) = model.component(component_id) else {
        return false;
    };
    let mut current = &component.root;
    for layout in chain {
        let sm::Node::Instance(instance) = current else {
            return false;
        };
        if instance.component != *layout || instance.children.len() != 1 {
            return false;
        }
        current = &instance.children[0];
    }
    true
}

fn expand_model_inner(
    model: &sm::SourceModel,
    requested_options: &ExpandOptions,
    before_observer_delivery: bool,
    marks: &motion::Marks,
) -> Result<ExpandedModel, ExpandError> {
    let mut scoped;
    let model = if model
        .document_style
        .as_ref()
        .is_some_and(|doc| doc.page_styles.is_some())
    {
        scoped = model.clone();
        select_page_styles(&mut scoped, &requested_options.component)?;
        &scoped
    } else {
        model
    };
    let mut options = requested_options.clone();
    let base_initial_font_size = options
        .viewport
        .map(|viewport| viewport.initial_font_size)
        .unwrap_or(16.0);
    let proven_root_font_size =
        proven_document_root_font_size(model, options.viewport, base_initial_font_size);
    let proven_color_scheme =
        proven_document_color_scheme(model, options.viewport, base_initial_font_size);
    let selected_root_font_size = options.root_font_size.or(proven_root_font_size);
    if let Some(viewport) = &mut options.viewport {
        viewport.color_scheme = proven_color_scheme;
        if let Some(root_font_size) = selected_root_font_size {
            viewport.initial_font_size = root_font_size;
        }
    }
    let options = &options;
    let Some(target) = model
        .components
        .iter()
        .find(|component| component.id == options.component)
    else {
        return Err(error(format!(
            "component {:?} does not exist in the model",
            options.component
        )));
    };
    let target_location = target.location.clone();
    let mut expander = Expander::new(model, options);
    let mut expanded = if options.settled_execution {
        expander.expand_component(
            &options.component,
            ComponentProps {
                values: BTreeMap::new(),
                unproven: BTreeMap::new(),
                class_values: BTreeMap::new(),
            },
            &[],
            ComponentExpansionContext {
                contexts: None,
                open_props: false,
                viewport: options.viewport,
                route_outlet: None,
            },
        )
    } else {
        let mut distinct_chains: BTreeSet<&[String]> = BTreeSet::new();
        for screen in &model.screens {
            if screen.component == options.component {
                distinct_chains.insert(screen.layout_chain.as_slice());
            }
        }
        if distinct_chains.len() > 1 {
            vec![expander.placeholder_with_subject(
                format!(
                    "ambiguous route layoutChain across screens for component {}",
                    options.component
                ),
                "layout",
                &target_location,
            )]
        } else if let Some(chain) = distinct_chains.into_iter().next().filter(|chain| {
            !chain.is_empty()
                && !component_already_composes_layout_chain(model, &options.component, chain)
        }) {
            expander.report.notes.push(format!(
                "composed screen layoutChain: {}",
                chain.join(" -> ")
            ));
            let mut full_chain = chain.to_vec();
            full_chain.push(options.component.clone());
            expander.expand_layout_chain(&full_chain, None, options.viewport, &target_location)
        } else {
            expander.expand_component(
                &options.component,
                ComponentProps {
                    values: BTreeMap::new(),
                    unproven: BTreeMap::new(),
                    class_values: BTreeMap::new(),
                },
                &[],
                ComponentExpansionContext {
                    contexts: None,
                    open_props: false,
                    viewport: options.viewport,
                    route_outlet: None,
                },
            )
        }
    };
    if expanded.is_empty() {
        expanded =
            vec![expander.placeholder_with_subject("empty expansion", "empty", &target_location)];
    }
    let synthetic_root = expanded.len() != 1;
    let root = if synthetic_root {
        expander.report.notes.push(
            "the target expansion produced zero or multiple root nodes; a structural div groups them".to_owned(),
        );
        sm::Node::Element(sm::Element {
            prop_sources: vec![],
            id: "dui-expand-root".to_owned(),
            tag: "div".to_owned(),
            role: Some(sm::ElementRole::Container),
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children: expanded,
            shadow_root: None,
            location: target_location,
        })
    } else {
        expanded.remove(0)
    };
    expander.report.synthetic_root = synthetic_root;
    let mut root = root;
    let ancestry = document_ancestry::apply_document_ancestry_proofs(
        &mut root,
        model,
        &options.component,
        &options.values,
        options.settled_execution,
    );
    expander.report.document_ancestry_proofs_applied = ancestry.applied;
    expander.report.document_ancestry_proofs_rejected = ancestry.rejected;
    let (id_map, dom_facts) = assign_expanded_ids(
        &mut root,
        &options.component,
        &expander.dom_instance_source_ids,
        &expander.dom_facts,
        &mut expander.report.sources,
    );
    controls::name_slots(&mut root);
    drop_empty_unresolved_values(&mut root);
    marks.put(&mut root);
    html_content::complete(&mut root);
    html_content::mark_focus(&mut root);
    expander.report.built_css_cascade = cascade::decide_built_css_cascade(
        &mut root,
        model,
        cascade::CascadeOptions {
            component: &options.component,
            viewport: options.viewport,
            base_initial_font_size,
            color_scheme: proven_color_scheme,
            dom_facts: &dom_facts,
            settled_execution: options.settled_execution,
            before_observer_delivery,
            font_minimums: options.values.environment.font_minimums,
            scrollbar: options.values.environment.scrollbar,
            proven_container_inline_sizes: &options.proven_container_inline_sizes,
        },
    );
    simplify_proven_equality_conditions(&mut root);
    drop_empty_unresolved_values(&mut root);
    cascade::detach_generated_boxes(&mut root);
    // Match against the full library above, then publish only the selected tree.
    let mut output = model.with_component_root(target, root);
    output.document_ancestry.clear();
    motion::place(&mut output.animations, &expander.report.sources);
    for motion in &mut output.motion {
        if let Some(mapped) = id_map.get(&motion.target) {
            motion.target = mapped.clone();
        }
    }
    for edge in &mut output.edges {
        if let Some(values) = expander.edge_target_values.get(&edge.id)
            && let sm::EdgeTarget::Opaque { expr } = &mut edge.to
        {
            *expr = expanded_edge_target(values);
        }
        if let Some(mapped) = id_map.get(&edge.from) {
            edge.from = mapped.clone();
        }
    }
    output
        .screens
        .retain(|screen| screen.component == options.component);
    for screen in &mut output.screens {
        screen.layout_chain.clear();
    }
    if let Some(document_style) = &mut output.document_style {
        refine_static_font_screen_evidence(document_style, options.viewport);
        document_style
            .display_classes
            .retain(|component, _| component == "*" || component == &options.component);
        let target_screens: BTreeSet<&str> = output
            .screens
            .iter()
            .map(|screen| screen.id.as_str())
            .collect();
        document_style
            .style_evidence
            .retain(|evidence| target_screens.contains(evidence.screen.as_str()));
        // Schema-v1 models written before screen-scoped style evidence existed already
        // carry document-level external stylesheet facts. Those sheets are not part of the
        // author cascade, so expose them through the same additive incomplete-evidence
        // marker rather than silently dropping the evidence during expansion.
        let external_stylesheets = document_style.external_stylesheets.clone();
        if !external_stylesheets.is_empty() {
            let screens: Vec<String> = output
                .screens
                .iter()
                .map(|screen| screen.id.clone())
                .collect();
            for screen in screens {
                for href in &external_stylesheets {
                    document_style.record_style_evidence(
                        &screen,
                        Some(sm::StyleEvidenceKind::StylesheetLink),
                        Some(sm::UnreadableStylesheet {
                            href: href.clone(),
                            reason: "external stylesheet rules are unavailable without fetching"
                                .into(),
                        }),
                    );
                }
            }
        }
        if document_style.is_empty() {
            output.document_style = None;
        }
    }
    for motion in &mut output.motion {
        if let Some(mapped) = id_map.get(&motion.target) {
            motion.target = mapped.clone();
        }
    }
    output
        .motion
        .retain(|motion| id_map.values().any(|id| id == &motion.target));
    let screens: BTreeSet<String> = output
        .screens
        .iter()
        .map(|screen| screen.id.clone())
        .collect();
    for edge in &mut output.edges {
        if let Some(mapped) = id_map.get(&edge.from) {
            edge.from = mapped.clone();
        }
    }
    output.edges.retain(|edge| {
        id_map.values().any(|id| id == &edge.from)
            && match &edge.to {
                sm::EdgeTarget::Screen { screen } => screens.contains(screen),
                sm::EdgeTarget::Route { .. } | sm::EdgeTarget::Opaque { .. } => true,
            }
    });
    let proven_color_scheme =
        proven_color_scheme.or_else(|| html_color_scheme(&output, options.viewport));
    let control_scheme = proven_color_scheme
        .or_else(|| options.viewport?.media.prefers_color_scheme)
        .unwrap_or(sm::ColorScheme::Light);
    for reason in dui_core::controls::expand(&mut output, control_scheme).map_err(error)? {
        expander.report.placeholders += 1;
        *expander
            .report
            .placeholders_by_reason
            .entry(reason)
            .or_default() += 1;
    }
    if let Some(color_scheme) = proven_color_scheme {
        let document_style = output.document_style.get_or_insert_with(Default::default);
        document_style.color_scheme = Some(color_scheme);
        expander.report.notes.push(format!(
            "document color scheme proven from documentStyle.root: {}",
            match color_scheme {
                sm::ColorScheme::Light => "light",
                sm::ColorScheme::Dark => "dark",
            }
        ));
    }
    if let Some(root_font_size) = selected_root_font_size {
        let document_style = output.document_style.get_or_insert_with(Default::default);
        document_style.root_font_size = Some(sm::Length {
            value: root_font_size,
            unit: sm::LengthUnit::Px,
        });
        expander
            .report
            .notes
            .push(if options.root_font_size.is_some() {
                format!("root font size uses the explicit {root_font_size}px override")
            } else {
                format!("root font size proven from documentStyle.root: {root_font_size}px")
            });
    } else {
        expander.report.notes.push(
            "document root font size is unproven; renderers use their visible 16px fallback"
                .to_owned(),
        );
    }
    let web_input = cascade::web_document_input(model);
    if web_input
        && !output
            .files
            .iter()
            .any(|file| file.path == dui_css::ua::html_user_agent_source_file().path)
    {
        output
            .files
            .push(dui_css::ua::html_user_agent_source_file());
        for file in [
            dui_css::ua::svg_user_agent_source_file(),
            dui_css::ua::chromium_ua_baseline_source_file(),
        ] {
            if !output.files.iter().any(|known| known.path == file.path) {
                output.files.push(file);
            }
        }
        output
            .files
            .sort_by(|left, right| left.path.cmp(&right.path));
    }
    viewport::resolve_viewport_lengths(
        &mut output,
        options.viewport,
        options.values.environment.safe_area.unwrap_or_default(),
    );
    expander.report.refinement_values_removed = strip_model_refinements(&mut output);
    let (unresolved_declarations, unresolved_style_entries) = model_drawability_counts(&output);
    expander.report.unresolved_declarations_by_reason = unresolved_declarations;
    expander.report.unresolved_style_entries_by_reason = unresolved_style_entries;
    output.viewport_values = expander.viewport_values.clone();
    output.environment = Some(sm::ExpansionEnvironment {
        language: options.values.environment.language.clone(),
        language_source: options.values.environment.language_source,
        font_minimums: options.values.environment.font_minimums,
        scrollbar: options.values.environment.scrollbar,
        safe_area: options.values.environment.safe_area,
    });
    expander.report.environment = output
        .environment
        .clone()
        .unwrap_or_else(sm::ExpansionEnvironment::default);
    for (slot, value) in &options.values.slots {
        if let Some(provenance) = options.values.slot_provenance.get(slot)
            && provenance.starts_with("mock:")
        {
            output.mock_values.push(sm::MockValue {
                slot: Some(slot.clone()),
                expression: None,
                value: value.clone(),
                provenance: provenance.clone(),
            });
        }
    }
    for (expression, value) in &options.values.expressions {
        if let Some(provenance) = options.values.expression_provenance.get(expression)
            && provenance.starts_with("mock:")
        {
            output.mock_values.push(sm::MockValue {
                slot: None,
                expression: Some(expression.clone()),
                value: value.clone(),
                provenance: provenance.clone(),
            });
        }
    }
    output.mock_values.sort_by(|left, right| {
        left.slot
            .cmp(&right.slot)
            .then(left.expression.cmp(&right.expression))
    });
    dui_core::source_model::validate(&output).map_err(|errors| {
        error(
            errors
                .iter()
                .take(6)
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; "),
        )
    })?;
    Ok(ExpandedModel {
        model: output,
        report: expander.report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_mask_shorthand_beside_another_mask_key_has_no_known_order() {
        let object = |entries: &[(&str, &str)]| RuntimeObject {
            fields: entries
                .iter()
                .map(|(key, value)| ((*key).to_owned(), RuntimeValue::String((*value).into())))
                .collect(),
            closed: true,
            excluded_keys: BTreeSet::new(),
        };
        let value = |entries: &[(&str, &str)]| {
            runtime_mask_input(&object(entries))
                .expect("mask input")
                .inline_value()
                .0
        };
        let mixed = value(&[("mask", "url(a.svg) no-repeat"), ("WebkitMaskSize", "20px")]);
        assert!(
            matches!(&mixed, sm::StyleValue::Unresolved { reason, .. } if reason.contains("mask-layer")),
            "{mixed:?}"
        );
        let sm::StyleValue::Unresolved { text, .. } = &mixed else {
            unreachable!()
        };
        assert!(text.contains("declaration order"), "{text}");
        assert!(matches!(
            value(&[("mask", "url(a.svg) no-repeat")]),
            sm::StyleValue::FillLayers { .. }
        ));
        // css-5: keys that write the same longhand values compose in any order.
        let pair = value(&[
            ("WebkitMask", "url(a.svg) no-repeat center"),
            ("mask", "url(a.svg) no-repeat center"),
        ]);
        assert!(
            matches!(pair, sm::StyleValue::FillLayers { .. }),
            "{pair:?}"
        );
        // Two keys with different values for one longhand have no known order.
        let sizes = value(&[("WebkitMaskSize", "10px"), ("maskSize", "20px")]);
        assert!(
            matches!(&sizes, sm::StyleValue::Unresolved { text, .. } if text.contains("declaration order")),
            "{sizes:?}"
        );
    }

    fn location() -> Value {
        json!({"file":"src/test.tsx","line":1,"column":1,"start":0,"end":1})
    }

    fn slot(component: &str, name: &str, kind: &str) -> Value {
        json!({
            "id": format!("{component}.{name}"),
            "name": name,
            "kind": kind,
            "type": {"kind":"unknown"},
            "source": name,
            "origin": "syntax",
            "location": location(),
        })
    }

    fn component(id: &str, root: Value, slots: Vec<Value>) -> Value {
        let mut component = json!({
            "id": id,
            "name": id.rsplit('#').next().unwrap_or(id),
            "location": location(),
            "root": root,
        });
        if !slots.is_empty() {
            component["slots"] = Value::Array(slots);
        }
        component
    }

    fn element(id: &str, tag: &str, children: Vec<Value>) -> Value {
        json!({
            "kind":"element",
            "id":id,
            "tag":tag,
            "children":children,
            "location":location(),
        })
    }

    fn text(id: &str, parts: Vec<Value>) -> Value {
        json!({"kind":"text","id":id,"parts":parts,"location":location()})
    }

    fn slot_expr(component: &str, name: &str) -> Value {
        json!({"kind":"slot","slot":format!("{component}.{name}")})
    }

    fn model(components: Vec<Value>) -> sm::SourceModel {
        serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[{"path":"src/test.tsx","language":"typescript","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],
            "components":components,
        }))
        .expect("test model must deserialize")
    }

    fn expand(
        model: &sm::SourceModel,
        slots: BTreeMap<String, Value>,
    ) -> Result<ExpandedModel, ExpandError> {
        expand_model(
            model,
            &ExpandOptions {
                component: "root".to_owned(),
                values: InputValues {
                    slots,
                    ..InputValues::default()
                },
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
    }

    fn root_component(model: &sm::SourceModel) -> &sm::Component {
        model
            .components
            .iter()
            .find(|component| component.id == "root")
            .expect("root component")
    }

    fn registry_class(helper: &str, arguments: Vec<Value>, config: Value) -> Value {
        let mut registry = json!({
            "rule":"test-0",
            "package":"test@1.0.0",
            "helper":helper,
            "arguments":arguments,
        });
        if !config.is_null() {
            registry["config"] = config;
        }
        json!({"kind":"registryClass","registryClass":registry})
    }

    fn class_evidence(expanded: &ExpandedModel) -> &sm::ElementClassEvidence {
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        root.class_evidence.as_ref().expect("class evidence")
    }

    fn expand_class_expr(expr: Value, slots: BTreeMap<String, Value>) -> ExpandedModel {
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({"className":expr});
        let root = component(
            "root",
            root_element,
            vec![
                slot("root", "flag", "external"),
                slot("root", "className", "external"),
                slot("root", "tone", "external"),
            ],
        );
        let source = model(vec![root]);
        expand(&source, slots).expect("registry helper expansion")
    }

    #[test]
    fn incomplete_table_facade_does_not_invent_missing_runtime_state() {
        let table_initial = json!({"kind":"object","properties":{
            "$duiTable":{"kind":"literal","value":1},
            "data":{"kind":"slot","slot":"root.data"},
            "columns":{"kind":"literal","value":[]},
            "state":{"kind":"object","properties":{
                "pagination":{"kind":"object","properties":{
                    "pageIndex":{"kind":"literal","value":0},
                    "pageSize":{"kind":"literal","value":10}
                }}
            }}
        }});
        let mut table_slot = slot("root", "table", "external");
        table_slot["initial"] = table_initial;
        let mut root_element = element("root@0", "button", vec![]);
        root_element["props"] = json!({
            "data-next-disabled":{"kind":"unary","operator":"!","value":{"kind":"slot","slot":"root.table","path":["canNextPage"]}}
        });
        let root = component(
            "root",
            root_element,
            vec![slot("root", "data", "prop"), table_slot],
        );
        let source = model(vec![root]);

        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_ne!(
            root.props.get("data-next-disabled"),
            Some(&sm::Expr::Literal { value: true.into() }),
            "an unproven table must not make a missing facade member undefined: {:#?}",
            root.props.get("data-next-disabled")
        );

        let rows = Value::Array((0..11).map(|_| json!({})).collect());
        let expanded =
            expand(&source, BTreeMap::from([("root.data".to_owned(), rows)])).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("data-next-disabled"),
            Some(&sm::Expr::Literal {
                value: false.into()
            }),
            "a proven second page must still evaluate through the table runtime: {:#?}",
            root.props.get("data-next-disabled")
        );
    }

    #[test]
    fn unproven_element_props_remain_attribute_evidence() {
        let mut root_element = element("root@0", "button", vec![]);
        root_element["props"] = json!({
            "disabled":{"kind":"unary","operator":"!","value":{"kind":"slot","slot":"root.enabled"}}
        });
        let root = component(
            "root",
            root_element,
            vec![slot("root", "enabled", "external")],
        );
        let source = model(vec![root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert!(
            matches!(root.props.get("disabled"), Some(sm::Expr::Opaque { .. })),
            "an unproven DOM prop must remain explicit attribute evidence: {:#?}",
            root.props.get("disabled")
        );
    }

    #[test]
    fn pure_functions_capture_scope_and_builtins_are_bounded() {
        let closure = json!({
            "kind":"call",
            "callee":{
                "kind":"call",
                "callee":{
                    "kind":"function",
                    "parameters":[{"kind":"identifier","name":"prefix"}],
                    "body":{
                        "kind":"function",
                        "parameters":[{"kind":"identifier","name":"value"}],
                        "body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"prefix"},"right":{"kind":"binding","name":"value"}}
                    }
                },
                "arguments":[{"kind":"literal","value":"pre-"}]
            },
            "arguments":[{"kind":"literal","value":"value"}]
        });
        let map = json!({"kind":"builtin","name":"map","arguments":[
            {"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2}]},
            {"kind":"function","parameters":[{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"n"},"right":{"kind":"literal","value":1}}}
        ]});
        let filter = json!({"kind":"builtin","name":"filter","arguments":[
            {"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2},{"kind":"literal","value":3}]},
            {"kind":"function","parameters":[{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":">","left":{"kind":"binding","name":"n"},"right":{"kind":"literal","value":1}}}
        ]});
        let find_index = json!({"kind":"builtin","name":"findIndex","arguments":[
            {"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2},{"kind":"literal","value":3}]},
            {"kind":"function","parameters":[{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":">","left":{"kind":"binding","name":"n"},"right":{"kind":"literal","value":1}}}
        ]});
        let regex = json!({"kind":"object","properties":{
            "$duiPureRegex":{"kind":"literal","value":true},
            "pattern":{"kind":"literal","value":"a"},
            "global":{"kind":"literal","value":true}
        }});
        let regex_test = json!({"kind":"object","properties":{
            "$duiPureRegex":{"kind":"literal","value":true},
            "pattern":{"kind":"literal","value":"(^|\\s)w-auto(\\s|$)"},
            "global":{"kind":"literal","value":false}
        }});
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "data-closure": closure,
            "data-encode": {"kind":"builtin","name":"encodeURIComponent","arguments":[{"kind":"literal","value":"a b#"}]},
            "data-replace": {"kind":"builtin","name":"replace","arguments":[{"kind":"literal","value":"a b a"},regex,{"kind":"literal","value":"x"}]},
            "data-trim": {"kind":"builtin","name":"trim","arguments":[{"kind":"literal","value":"  ok  "}]},
            "data-slice": {"kind":"builtin","name":"slice","arguments":[{"kind":"literal","value":"abcdef"},{"kind":"literal","value":1},{"kind":"literal","value":3}]},
            "data-map": map,
            "data-filter": filter,
            "data-round": {"kind":"builtin","name":"round","arguments":[{"kind":"literal","value":2.5}]},
            "data-boolean": {"kind":"builtin","name":"boolean","arguments":[{"kind":"literal","value":""}]},
            "data-string": {"kind":"builtin","name":"string","arguments":[{"kind":"literal","value":2.0}]},
            "data-math": {"kind":"builtin","name":"math.max","arguments":[{"kind":"literal","value":2},{"kind":"builtin","name":"math.min","arguments":[{"kind":"literal","value":9},{"kind":"literal","value":4}]}]},
            "data-reduce": {"kind":"builtin","name":"reduce","arguments":[{"kind":"array","items":[{"kind":"literal","value":1},{"kind":"literal","value":2},{"kind":"literal","value":3}]},{"kind":"function","parameters":[{"kind":"identifier","name":"sum"},{"kind":"identifier","name":"n"}],"body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"sum"},"right":{"kind":"binding","name":"n"}}},{"kind":"literal","value":0}]},
            "data-sorted": {"kind":"builtin","name":"toSorted","arguments":[{"kind":"array","items":[{"kind":"literal","value":3},{"kind":"literal","value":1},{"kind":"literal","value":2}]},{"kind":"function","parameters":[{"kind":"identifier","name":"a"},{"kind":"identifier","name":"b"}],"body":{"kind":"binary","operator":"-","left":{"kind":"binding","name":"a"},"right":{"kind":"binding","name":"b"}}}]},
            "data-join": {"kind":"builtin","name":"join","arguments":[{"kind":"array","items":[{"kind":"literal","value":"a"},{"kind":"literal","value":"b"}]},{"kind":"literal","value":"-"}]},
            "data-arithmetic": {"kind":"binary","operator":"-","left":{"kind":"literal","value":10},"right":{"kind":"binary","operator":"*","left":{"kind":"literal","value":4},"right":{"kind":"literal","value":2}}},
            "data-query": {"kind":"builtin","name":"urlSearchParams.get","arguments":[{"kind":"builtin","name":"urlSearchParams","arguments":[{"kind":"literal","value":"?width=390&name=a+b"}]},{"kind":"literal","value":"width"}]},
            "data-spread": {"kind":"builtin","name":"array","arguments":[{"kind":"literal","value":1},{"kind":"builtin","name":"spread","arguments":[{"kind":"builtin","name":"set","arguments":[{"kind":"array","items":[{"kind":"literal","value":2},{"kind":"literal","value":2},{"kind":"literal","value":3}]}]}]}]},
            "data-set-add": {"kind":"builtin","name":"setAdd","arguments":[{"kind":"array","items":[{"kind":"literal","value":2}]},{"kind":"literal","value":2}]},
            "data-number-int": {"kind":"binary","operator":"&&","left":{"kind":"builtin","name":"number.isInteger","arguments":[{"kind":"builtin","name":"number","arguments":[{"kind":"literal","value":"4"}]}]},"right":{"kind":"unary","operator":"typeof","value":{"kind":"literal","value":"x"}}},
            "data-missing-literal-key": {"kind":"binary","operator":"===","left":{"kind":"index","object":{"kind":"literal","value":{"items":[]}},"key":{"kind":"literal","value":"sourceModel"}},"right":{"kind":"undefined"}},
            "data-missing-locale-filter": {"kind":"builtin","name":"filter","arguments":[{"kind":"builtin","name":"map","arguments":[{"kind":"array","items":[{"kind":"literal","value":{"width":390}}]},{"kind":"function","parameters":[{"kind":"identifier","name":"cell"}],"body":{"kind":"index","object":{"kind":"binding","name":"cell"},"key":{"kind":"literal","value":"locale"}}}]},{"kind":"function","parameters":[{"kind":"identifier","name":"locale"}],"body":{"kind":"binary","operator":"===","left":{"kind":"unary","operator":"typeof","value":{"kind":"binding","name":"locale"}},"right":{"kind":"literal","value":"string"}}}]},
        });
        root_element["props"]["data-record-missing-key"] = json!({"kind":"binary","operator":"===","left":{"kind":"index","object":{"kind":"record","base":{"kind":"object","properties":{"width":{"kind":"literal","value":24}}},"fields":{"className":{"kind":"literal","value":"lucide"}}},"key":{"kind":"literal","value":"height"}},"right":{"kind":"undefined"}});
        root_element["props"]["data-record-unknown-field-key"] = json!({"kind":"binary","operator":"in","left":{"kind":"literal","value":"maybe"},"right":{"kind":"record","base":{"kind":"object","properties":{"width":{"kind":"literal","value":24}}},"fields":{"maybe":{"kind":"opaque","text":"unproven-record-field","reads":[]}}}});
        root_element["props"]["data-fixed"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":2.675},{"kind":"literal","value":2}]});
        root_element["props"]["data-fixed-tie"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":0.125},{"kind":"literal","value":2}]});
        root_element["props"]["data-fixed-negative"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":-0.004},{"kind":"literal","value":2}]});
        root_element["props"]["data-fixed-default"] = json!({"kind":"builtin","name":"number.toFixed","arguments":[{"kind":"literal","value":2.5}]});
        root_element["props"]["data-find-index"] = find_index;
        root_element["props"]["data-index-of"] = json!({"kind":"builtin","name":"indexOf","arguments":[{"kind":"literal","value":"alpha/beta?x"},{"kind":"literal","value":"/"}]});
        root_element["props"]["data-split"] = json!({"kind":"builtin","name":"split","arguments":[{"kind":"literal","value":"alpha/beta?x"},{"kind":"literal","value":"?"}]});
        root_element["props"]["data-regex-test"] = json!({"kind":"builtin","name":"regexTest","arguments":[
            regex_test,
            {"kind":"literal","value":"relative w-full"}
        ]});
        let root = component("root", root_element, vec![]);
        let source = model(vec![root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let expected = [
            ("data-closure", json!("pre-value")),
            ("data-encode", json!("a%20b%23")),
            ("data-replace", json!("x b x")),
            ("data-regex-test", json!(false)),
            ("data-trim", json!("ok")),
            ("data-slice", json!("bc")),
            ("data-map", json!([2.0, 3.0])),
            ("data-filter", json!([2.0, 3.0])),
            ("data-find-index", json!(1.0)),
            ("data-index-of", json!(5.0)),
            ("data-split", json!(["alpha/beta", "x"])),
            ("data-round", json!(3.0)),
            ("data-fixed", json!("2.67")),
            ("data-fixed-tie", json!("0.13")),
            ("data-fixed-negative", json!("-0.00")),
            ("data-fixed-default", json!("3")),
            ("data-boolean", json!(false)),
            ("data-string", json!("2")),
            ("data-math", json!(4.0)),
            ("data-reduce", json!(6.0)),
            ("data-sorted", json!([1.0, 2.0, 3.0])),
            ("data-join", json!("a-b")),
            ("data-arithmetic", json!(2.0)),
            ("data-query", json!("390")),
            ("data-spread", json!([1.0, 2.0, 3.0])),
            ("data-set-add", json!([2.0])),
            ("data-number-int", json!("string")),
            ("data-missing-literal-key", json!(true)),
            ("data-record-missing-key", json!(true)),
            ("data-record-unknown-field-key", json!(true)),
            ("data-missing-locale-filter", json!([])),
        ];
        for (key, value) in expected {
            assert_eq!(
                root.props.get(key),
                Some(&sm::Expr::Literal {
                    value: value.clone()
                }),
                "{key}"
            );
        }
    }

    #[test]
    fn pure_collection_and_number_predicates_evaluate() {
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "data-set-has": {"kind":"builtin","name":"setHas","arguments":[{"kind":"array","items":[{"kind":"literal","value":2}]},{"kind":"literal","value":2}]},
            "data-array-is-array": {"kind":"builtin","name":"array.isArray","arguments":[{"kind":"array","items":[]}]},
            "data-number-finite": {"kind":"builtin","name":"number.isFinite","arguments":[{"kind":"literal","value":4}]},
            "data-map-get": {"kind":"builtin","name":"get","arguments":[{"kind":"builtin","name":"map.create","arguments":[{"kind":"array","items":[{"kind":"array","items":[{"kind":"literal","value":"a"},{"kind":"literal","value":2}]}]}]},{"kind":"literal","value":"a"}]},
            "data-map-has": {"kind":"builtin","name":"setHas","arguments":[{"kind":"builtin","name":"map.create","arguments":[]},{"kind":"literal","value":"a"}]}
        });
        let source = model(vec![component("root", root_element, vec![])]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        for (key, value) in [
            ("data-set-has", json!(true)),
            ("data-array-is-array", json!(true)),
            ("data-number-finite", json!(true)),
            ("data-map-get", json!(2.0)),
            ("data-map-has", json!(false)),
        ] {
            assert_eq!(
                root.props.get(key),
                Some(&sm::Expr::Literal { value }),
                "{key}"
            );
        }
    }

    #[test]
    fn clsx_combines_strings_arrays_objects_and_unproven_inputs() {
        let clsx = registry_class(
            "clsx",
            vec![
                json!({"kind":"literal","value":"base"}),
                json!({"kind":"array","items":[{"kind":"literal","value":"nested"},{"kind":"literal","value":false}]}),
                json!({"kind":"object","properties":{"on":{"kind":"literal","value":true},"off":{"kind":"literal","value":false}}}),
                json!({"kind":"object","properties":{"maybe":slot_expr("root","flag")}}),
                slot_expr("root", "className"),
            ],
            Value::Null,
        );
        let expanded = expand_class_expr(
            clsx,
            BTreeMap::from([("root.className".to_owned(), json!("caller"))]),
        );
        let evidence = class_evidence(&expanded);
        assert!(evidence.classes.iter().any(
            |class| class.name == "base" && class.presence == sm::ElementClassPresence::Present
        ));
        assert!(
            evidence.classes.iter().any(|class| class.name == "nested"
                && class.presence == sm::ElementClassPresence::Present)
        );
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == "on"
                    && class.presence == sm::ElementClassPresence::Present)
        );
        assert!(
            evidence.classes.iter().any(|class| class.name == "caller"
                && class.presence == sm::ElementClassPresence::Present)
        );
        assert!(evidence.classes.iter().any(
            |class| class.name == "maybe" && class.presence == sm::ElementClassPresence::Maybe
        ));
        assert!(!evidence.classes.iter().any(|class| class.name == "off"));
    }

    #[test]
    fn cva_evaluates_proven_variants_passthrough_and_compounds() {
        let cva = registry_class(
            "cva",
            vec![
                json!({"kind":"object","properties":{"tone":slot_expr("root","tone"),"className":{"kind":"literal","value":"pass"}}}),
            ],
            json!({
                "kind":"cva",
                "base":"base",
                "variants":{"tone":{"plain":"tone-plain","loud":"tone-loud"}},
                "defaultVariants":{"tone":"plain"},
                "compoundVariants":[{"variants":{"tone":["loud"]},"classes":["compound"]}],
            }),
        );
        let expanded = expand_class_expr(
            cva,
            BTreeMap::from([("root.tone".to_owned(), json!("loud"))]),
        );
        let evidence = class_evidence(&expanded);
        for class in ["base", "pass"] {
            assert!(
                evidence.classes.iter().any(|entry| entry.name == class
                    && entry.presence == sm::ElementClassPresence::Present),
                "{class} must be proven present"
            );
        }
        for class in ["tone-loud", "compound"] {
            assert!(
                evidence.classes.iter().any(|entry| entry.name == class
                    && entry.presence == sm::ElementClassPresence::Present),
                "{class} must be selected by the proven variant"
            );
        }
        assert!(
            !evidence
                .classes
                .iter()
                .any(|entry| entry.name == "tone-plain")
        );
    }

    #[test]
    fn tailwind_merge_removes_later_conflicts_without_crossing_modifier_boundaries() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"px-2 md:px-3 px-4"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("className"),
            Some(&sm::Expr::Literal {
                value: json!("md:px-3 px-4")
            }),
            "the later unmodified padding wins while the media-modified class remains"
        );
    }

    #[test]
    fn tailwind_merge_preserves_partial_box_side_classes() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"px-3 pr-8"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        for name in ["px-3", "pr-8"] {
            assert!(
                evidence.classes.iter().any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
                "{name} remains because horizontal padding and one side are not full conflicts: {evidence:#?}"
            );
        }

        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"px-3 p-4"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        assert!(
            !evidence.classes.iter().any(|class| class.name == "px-3"),
            "the later all-side padding fully overrides horizontal padding: {evidence:#?}"
        );
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == "p-4"
                    && class.presence == sm::ElementClassPresence::Present),
            "{evidence:#?}"
        );
    }

    #[test]
    fn extended_theme_keys_and_merge_output_are_deterministic() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"text-caption text-caption text-body"})],
            json!({"kind":"tailwindMerge","theme":{"text":["caption","body"]}}),
        );
        let first = expand_class_expr(merge.clone(), BTreeMap::new());
        let second = expand_class_expr(merge, BTreeMap::new());
        assert_eq!(
            serde_json::to_value(&first.model).expect("json"),
            serde_json::to_value(&second.model).expect("json")
        );
        let sm::Node::Element(root) = &root_component(&first.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("className"),
            Some(&sm::Expr::Literal {
                value: json!("text-body")
            })
        );
    }

    #[test]
    fn omitted_class_props_are_empty_in_closed_instances() {
        let mut child_element = element("child@0", "section", vec![]);
        child_element["props"] = json!({
            "className":{"kind":"array","items":[
                {"kind":"literal","value":"base"},
                slot_expr("child", "className"),
            ]}
        });
        let child = component(
            "child",
            child_element,
            vec![slot("child", "className", "prop")],
        );
        let instance = json!({
            "kind":"instance",
            "id":"root@instance",
            "component":"child",
            "props":{},
            "location":location(),
        });
        let root = component("root", element("root@0", "div", vec![instance]), vec![]);
        let source = model(vec![child, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(child)] = root.children.as_slice() else {
            panic!("instance must become one element")
        };
        let evidence = child.class_evidence.as_ref().expect("class evidence");
        assert!(evidence.closed, "{evidence:#?}");
        assert!(evidence.classes.iter().any(
            |class| class.name == "base" && class.presence == sm::ElementClassPresence::Present
        ));
    }

    #[test]
    fn uncertain_merge_conflicts_do_not_contaminate_unrelated_classes() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"inline-flex border border-border"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        assert!(
            evidence
                .classes
                .iter()
                .any(|class| class.name == "inline-flex"
                    && class.presence == sm::ElementClassPresence::Present)
        );
    }

    #[test]
    fn appearance_utilities_do_not_make_width_uncertain() {
        let merge = registry_class(
            "tailwindMerge",
            vec![json!({"kind":"literal","value":"w-full appearance-none"})],
            Value::Null,
        );
        let expanded = expand_class_expr(merge, BTreeMap::new());
        let evidence = class_evidence(&expanded);
        for name in ["w-full", "appearance-none"] {
            assert!(
                evidence.classes.iter().any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
                "{name} must stay proven: {evidence:#?}"
            );
        }
    }

    #[test]
    fn instance_props_bind_into_the_inlined_element_tree() {
        let child = component(
            "child",
            element(
                "child@0",
                "section",
                vec![text("child@1", vec![slot_expr("child", "message")])],
            ),
            vec![slot("child", "message", "prop")],
        );
        let instance = json!({
            "kind":"instance",
            "id":"root@instance",
            "component":"child",
            "props":{"message":slot_expr("root","message")},
            "location":location(),
        });
        let root = component(
            "root",
            element("root@0", "div", vec![instance]),
            vec![slot("root", "message", "external")],
        );
        let source = model(vec![child, root]);
        let expanded = expand(
            &source,
            BTreeMap::from([("root.message".to_owned(), json!("hello"))]),
        )
        .expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(child)] = root.children.as_slice() else {
            panic!("instance must become one element")
        };
        assert_eq!(child.tag, "section");
        let [sm::Node::Text(text)] = child.children.as_slice() else {
            panic!("child text must survive")
        };
        assert_eq!(
            text.parts,
            vec![sm::Expr::Literal {
                value: json!("hello")
            }]
        );
    }

    #[test]
    fn unproven_delegated_class_stays_an_unresolved_marker() {
        let rendered_link = json!({
            "kind":"element",
            "id":"caller@link",
            "tag":"Link",
            "module":"@tanstack/react-router",
            "props":{"to":{"kind":"literal","value":"/orgs/new"}},
            "children":[text("caller@label",vec![json!({"kind":"literal","value":"label"})])],
            "location":location(),
        });
        let create = json!({
            "kind":"createElement",
            "id":"child@rendered",
            "tag":slot_expr("child","render"),
            "renderDelegate":true,
            "props":{
                "className":{
                    "kind":"opaque",
                    "text":"buttonClass(className)",
                    "reads":[slot_expr("child","className")]
                }
            },
            "location":location(),
        });
        let child = component(
            "child",
            create,
            vec![
                slot("child", "render", "prop"),
                slot("child", "className", "prop"),
            ],
        );
        let instance = json!({
            "kind":"instance",
            "id":"root@button",
            "component":"child",
            "props":{
                "render":{"kind":"nodeValue","node":rendered_link},
                "className":{"kind":"literal","value":"mt-2 w-fit"}
            },
            "location":location(),
        });
        let root = component("root", element("root@0", "div", vec![instance]), vec![]);
        let source = model(vec![child, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(link)] = root.children.as_slice() else {
            panic!("delegated render must produce one element")
        };
        assert_eq!(link.tag, "Link");
        assert!(
            link.unresolved_style.iter().any(|unresolved| {
                unresolved.syntax == sm::StyleSyntax::Class
                    && unresolved.text == "useRender delegated className"
            }),
            "unproven delegated class evidence must stay explicit: {link:#?}"
        );
    }

    #[test]
    fn unknown_branch_conditions_stay_explicit_placeholders() {
        let branch = json!({
            "kind":"branch",
            "id":"root@branch",
            "on":slot_expr("root","missing"),
            "arms":[
                {"when":{"truthy":true},"children":[element("root@yes","div",Vec::new())]},
                {"when":"otherwise","children":[element("root@no","div",Vec::new())]}
            ],
            "location":location(),
        });
        let root = component("root", branch, vec![]);
        let source = model(vec![root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        assert!(matches!(
            root_component(&expanded.model).root,
            sm::Node::Placeholder(_)
        ));
        assert_eq!(expanded.report.placeholders, 1);
    }

    #[test]
    fn lists_unroll_with_their_item_scope() {
        let list = json!({
            "kind":"list",
            "id":"root@list",
            "source":slot_expr("root","items"),
            "item":"item",
            "itemType":{"kind":"unknown"},
            "children":[text("root@item",vec![json!({"kind":"item","list":"root@list"})])],
            "location":location(),
        });
        let root = component(
            "root",
            element("root@0", "div", vec![list]),
            vec![slot("root", "items", "external")],
        );
        let source = model(vec![root]);
        let expanded = expand(
            &source,
            BTreeMap::from([("root.items".to_owned(), json!(["a", "b"]))]),
        )
        .expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let values: Vec<_> = root
            .children
            .iter()
            .filter_map(|node| match node {
                sm::Node::Text(text) => match text.parts.as_slice() {
                    [sm::Expr::Literal { value }] => Some(value.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(values, vec![json!("a"), json!("b")]);
    }

    #[test]
    fn nested_edge_targets_expand_in_their_source_scope() {
        let list = json!({
            "kind":"list",
            "id":"child@0.1",
            "source":{"kind":"literal","value":[{"href":"/first"}]},
            "item":"item",
            "itemType":{"kind":"unknown"},
            "children":[element("child@0.1.0", "a", vec![])],
            "location":location(),
        });
        let child = component(
            "child",
            element(
                "child@0",
                "div",
                vec![element("child@0.0", "a", vec![]), list],
            ),
            vec![slot("child", "href", "prop")],
        );
        let instance = json!({
            "kind":"instance",
            "id":"root@0.0",
            "component":"child",
            "props":{"href":{"kind":"literal","value":"/docs"}},
            "location":location(),
        });
        let root = component("root", element("root@0", "div", vec![instance]), vec![]);
        let mut source = model(vec![child, root]);
        let location = || sm::Location {
            file: "src/test.tsx".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        source.edges = vec![
            sm::Edge {
                id: "child@0.0:link".into(),
                from: "child@0.0".into(),
                kind: sm::EdgeKind::Link,
                to: sm::EdgeTarget::Opaque {
                    expr: sm::Expr::Slot {
                        slot: "child.href".into(),
                        path: vec![],
                    },
                },
                origin: sm::Origin::Syntax,
                location: location(),
            },
            sm::Edge {
                id: "child@0.1.0:link".into(),
                from: "child@0.1.0".into(),
                kind: sm::EdgeKind::Link,
                to: sm::EdgeTarget::Opaque {
                    expr: sm::Expr::Item {
                        list: "child@0.1".into(),
                        path: vec!["href".into()],
                    },
                },
                origin: sm::Origin::Syntax,
                location: location(),
            },
        ];
        sm::validate(&source).expect("source model");

        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let targets: Vec<_> = expanded
            .model
            .edges
            .iter()
            .map(|edge| match &edge.to {
                sm::EdgeTarget::Opaque {
                    expr: sm::Expr::Literal { value },
                } => value.clone(),
                other => panic!("edge target must be expanded literally: {other:?}"),
            })
            .collect();
        assert_eq!(targets, vec![json!("/docs"), json!("/first")]);
    }

    #[test]
    fn instance_children_fill_an_outlet_in_their_lexical_scope() {
        let outlet = json!({
            "kind":"outlet",
            "id":"child@outlet",
            "slot":"child.children",
            "location":location(),
        });
        let child = component("child", element("child@0", "section", vec![outlet]), {
            let mut children_slot = slot("child", "children", "prop");
            children_slot["type"] = json!({"kind":"node"});
            vec![children_slot]
        });
        let instance = json!({
            "kind":"instance",
            "id":"root@instance",
            "component":"child",
            "children":[element("root@child","span",vec![
                text("root@text",vec![slot_expr("root","message")])
            ])],
            "location":location(),
        });
        let root = component(
            "root",
            element("root@0", "div", vec![instance]),
            vec![slot("root", "message", "external")],
        );
        let source = model(vec![child, root]);
        let expanded = expand(
            &source,
            BTreeMap::from([("root.message".to_owned(), json!("scoped"))]),
        )
        .expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(section)] = root.children.as_slice() else {
            panic!("instance must become a section")
        };
        let [sm::Node::Element(span)] = section.children.as_slice() else {
            panic!("outlet must contain the passed span")
        };
        assert_eq!(span.tag, "span");
        let [sm::Node::Text(text)] = span.children.as_slice() else {
            panic!("outlet text must survive")
        };
        assert_eq!(
            text.parts,
            vec![sm::Expr::Literal {
                value: json!("scoped")
            }]
        );
    }

    #[test]
    fn node_value_props_keep_a_nonempty_lexical_stack_for_closed_instances() {
        let tones = json!({"kind":"object","properties":{
            "calm":{"kind":"literal","value":"text-green-500"},
            "alert":{"kind":"literal","value":"text-blue-500"},
        }});
        let class_name = registry_class(
            "cn",
            vec![
                json!({"kind":"literal","value":"inline-flex"}),
                json!({"kind":"index","object":tones,"key":slot_expr("leaf","tone")}),
                json!({"kind":"binary","operator":"&&","left":{"kind":"literal","value":false},"right":{"kind":"literal","value":"pulse"}}),
                slot_expr("leaf", "className"),
            ],
            Value::Null,
        );
        let mut leaf_element = element("leaf@0", "span", vec![]);
        leaf_element["props"] = json!({"className":class_name});
        let leaf = component(
            "leaf",
            leaf_element,
            vec![
                slot("leaf", "className", "prop"),
                slot("leaf", "tone", "prop"),
            ],
        );
        let outlet = json!({
            "kind":"outlet",
            "id":"wrapper@outlet",
            "slot":"wrapper.content",
            "location":location(),
        });
        let wrapper = component("wrapper", element("wrapper@0", "section", vec![outlet]), {
            let mut content_slot = slot("wrapper", "content", "prop");
            content_slot["type"] = json!({"kind":"node"});
            vec![content_slot]
        });
        let leaf_instance = json!({
            "kind":"instance",
            "id":"root@leaf",
            "component":"leaf",
            "props":{"tone":{"kind":"literal","value":"alert"}},
            "location":location(),
        });
        let instance = json!({
            "kind":"instance",
            "id":"root@wrapper",
            "component":"wrapper",
            "props":{"content":{"kind":"nodeValue","node":leaf_instance}},
            "location":location(),
        });
        let root = component("root", element("root@0", "div", vec![instance]), vec![]);
        let source = model(vec![leaf, wrapper, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(wrapper)] = root.children.as_slice() else {
            panic!("wrapper instance must become one element")
        };
        let [sm::Node::Element(leaf)] = wrapper.children.as_slice() else {
            panic!("outlet must contain the leaf")
        };
        let evidence = leaf.class_evidence.as_ref().expect("class evidence");
        assert!(evidence.closed, "{evidence:#?}");
        for name in ["inline-flex", "text-blue-500"] {
            assert!(
                evidence.classes.iter().any(|class| class.name == name
                    && class.presence == sm::ElementClassPresence::Present),
                "{name} must be proven present: {evidence:#?}"
            );
        }
        assert!(
            !evidence.classes.iter().any(|class| class.name == "pulse"),
            "the proven-false && input contributes no pulse class: {evidence:#?}"
        );
    }

    #[test]
    fn recursive_instances_are_bounded_and_repeated_instances_get_unique_ids() {
        let recursive_instance = json!({
            "kind":"instance",
            "id":"child@again",
            "component":"child",
            "location":location(),
        });
        let child = component(
            "child",
            element("child@0", "div", vec![recursive_instance]),
            vec![],
        );
        let first = json!({
            "kind":"instance",
            "id":"root@first",
            "component":"child",
            "location":location(),
        });
        let second = json!({
            "kind":"instance",
            "id":"root@second",
            "component":"child",
            "location":location(),
        });
        let root = component(
            "root",
            element("root@0", "div", vec![first, second]),
            vec![],
        );
        let source = model(vec![child, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion validates");
        let mut ids = BTreeSet::new();
        fn collect(node: &sm::Node, ids: &mut BTreeSet<String>) {
            assert!(
                ids.insert(node.id().to_owned()),
                "duplicate id {}",
                node.id()
            );
            for child in node.children() {
                collect(child, ids);
            }
        }
        collect(&root_component(&expanded.model).root, &mut ids);
        assert!(expanded.report.placeholders >= 2);
    }

    #[test]
    fn conditional_spreads_keep_only_values_proven_equal_in_every_arm() {
        let spread = json!({
            "kind":"conditional",
            "condition":slot_expr("root","flag"),
            "consequent":{"kind":"object","properties":{"message":{"kind":"literal","value":"same"}}},
            "alternate":{"kind":"object","properties":{"message":{"kind":"literal","value":"same"}}}
        });
        let child = component(
            "child",
            element(
                "child@0",
                "section",
                vec![text("child@1", vec![slot_expr("child", "message")])],
            ),
            vec![slot("child", "message", "prop")],
        );
        let instance = json!({
            "kind":"instance",
            "id":"root@instance",
            "component":"child",
            "propSources":[spread],
            "location":location(),
        });
        let root = component(
            "root",
            element("root@0", "div", vec![instance]),
            vec![slot("root", "flag", "external")],
        );
        let source = model(vec![child, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Element(child)] = root.children.as_slice() else {
            panic!("instance must become one element")
        };
        assert!(
            child
                .children
                .iter()
                .any(|node| matches!(node, sm::Node::Text(_))),
            "the value common to both arms must remain usable"
        );
    }

    #[test]
    fn placeholder_reasons_carry_the_unproven_source_expression_across_props() {
        let child = component(
            "child",
            text("child@0", vec![slot_expr("child", "value")]),
            vec![slot("child", "value", "prop")],
        );
        let mut remote = slot("root", "remote", "external");
        remote["source"] = json!("useRender({ defaultTagName: \"button\" })");
        let instance = json!({
            "kind":"instance",
            "id":"root@instance",
            "component":"child",
            "props":{"value":slot_expr("root","remote")},
            "location":location(),
        });
        let root = component(
            "root",
            element("root@0", "div", vec![instance]),
            vec![remote],
        );
        let source = model(vec![child, root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let [sm::Node::Placeholder(placeholder)] = root.children.as_slice() else {
            panic!("the unproven value must stay a placeholder")
        };
        assert!(placeholder.reason.contains("value - unproven"));
        assert!(placeholder.reason.contains("external value remote"));
        assert!(
            placeholder
                .reason
                .contains("useRender({ defaultTagName: \"button\" })")
        );
        assert_eq!(
            expanded
                .report
                .placeholders_by_reason
                .get(&placeholder.reason),
            Some(&1)
        );
    }

    fn style_declaration(property: &str, value: Value) -> Value {
        json!({
            "property": property,
            "value": value,
            "from": {
                "syntax": "inline",
                "text": format!("{property}: fixture"),
                "location": location(),
            },
        })
    }

    #[test]
    fn known_branch_conditions_select_the_proven_arm() {
        let branch = json!({
            "kind":"branch",
            "id":"root@branch",
            "on":slot_expr("root","enabled"),
            "arms":[
                {"when":{"truthy":true},"children":[element("root@yes","strong",Vec::new())]},
                {"when":"otherwise","children":[element("root@no","em",Vec::new())]}
            ],
            "location":location(),
        });
        let root = component("root", branch, vec![slot("root", "enabled", "external")]);
        let source = model(vec![root]);
        let expanded = expand(
            &source,
            BTreeMap::from([("root.enabled".to_owned(), json!(true))]),
        )
        .expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("the proven branch arm must become an element")
        };
        assert_eq!(root.tag, "strong");
        assert_eq!(expanded.report.expanded_branches, 1);
    }

    #[test]
    fn unresolved_values_keep_their_envelope_but_never_their_refinement() {
        let mut target = element("root@0", "div", Vec::new());
        target["style"] = json!([
            style_declaration(
                "width",
                json!({
                    "kind":"unresolved",
                    "text":"var(--width)",
                    "reason":"Cannot prove the winning built CSS cascade",
                    "refinement":{"kind":"length","value":173,"unit":"px"},
                }),
            ),
            style_declaration(
                "height",
                json!({
                    "kind":"unresolved",
                    "text":"var(--height)",
                    "reason":"Unsupported value",
                }),
            ),
        ]);
        target["unresolvedStyle"] = json!([{
            "syntax":"stylesheet",
            "text":"@container (width > 10px)",
            "reason":"Unsupported at-rule",
            "location":location(),
        }]);
        let root = component("root", target, vec![]);
        let source = model(vec![root]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must stay an element")
        };
        assert_eq!(root.style.len(), 2);
        for declaration in &root.style {
            let sm::StyleValue::Unresolved {
                text,
                reason,
                refinement,
            } = &declaration.value
            else {
                panic!("unresolved declarations must keep the unresolved envelope")
            };
            assert!(refinement.is_none(), "{text} must not carry a refinement");
            assert!(!reason.is_empty());
        }
        assert_eq!(expanded.report.refinement_values_removed, 1);
        assert_eq!(
            expanded
                .report
                .unresolved_declarations_by_reason
                .get("Cannot prove the winning built CSS cascade"),
            Some(&1)
        );
        assert_eq!(
            expanded
                .report
                .unresolved_declarations_by_reason
                .get("Unsupported value"),
            Some(&1)
        );
        assert_eq!(
            expanded
                .report
                .unresolved_style_entries_by_reason
                .get("Unsupported at-rule"),
            Some(&1)
        );
        fn key_occurrences(value: &Value, key: &str) -> usize {
            match value {
                Value::Object(fields) => fields
                    .iter()
                    .map(|(name, value)| usize::from(name == key) + key_occurrences(value, key))
                    .sum(),
                Value::Array(items) => items.iter().map(|item| key_occurrences(item, key)).sum(),
                _ => 0,
            }
        }
        let serialized = serde_json::to_value(&expanded.model).expect("model serializes");
        assert_eq!(key_occurrences(&serialized, "refinement"), 0);
    }
    fn font_style(value: f64, when: Option<sm::Condition>) -> sm::StyleDeclaration {
        sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::FontSize,
            value: sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            },
            when,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("font-size:{value}px"),
                location: sm::Location {
                    file: "src/test.tsx".into(),
                    line: 1,
                    column: 1,
                    start: 0,
                    end: 1,
                },
            },
        }
    }

    fn color_scheme_style(value: &str, when: Option<sm::Condition>) -> sm::StyleDeclaration {
        sm::StyleDeclaration {
            important: None,
            property: sm::StyleProperty::ColorScheme,
            value: sm::StyleValue::Keyword {
                value: value.into(),
            },
            when,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from: sm::StyleSource {
                syntax: sm::StyleSyntax::Stylesheet,
                text: format!("color-scheme:{value}"),
                location: sm::Location {
                    file: "src/test.tsx".into(),
                    line: 1,
                    column: 1,
                    start: 0,
                    end: 1,
                },
            },
        }
    }

    fn expand_root_font_model(
        width: f64,
        declarations: Vec<sm::StyleDeclaration>,
        override_size: Option<f64>,
    ) -> ExpandedModel {
        let mut source = model(vec![component(
            "root",
            json!({
                "kind":"branch",
                "id":"branch",
                "on":{"kind":"viewportMatches","minWidth":{"value":30,"unit":"rem"}},
                "arms":[
                    {"when":{"truthy":true},"children":[element("yes","strong",Vec::new())]},
                    {"when":"otherwise","children":[element("no","em",Vec::new())]}
                ],
                "location":location(),
            }),
            Vec::new(),
        )]);
        source.document_style = Some(sm::DocumentStyle {
            root: Some(sm::DocumentElementStyle {
                style: declarations,
            }),
            ..Default::default()
        });
        expand_model(
            &source,
            &ExpandOptions {
                component: "root".into(),
                values: InputValues::default(),
                viewport: Some(Viewport {
                    width,
                    height: Some(844.0),
                    initial_font_size: 16.0,
                    color_scheme: None,
                    media: MediaEnvironment::default(),
                }),
                root_font_size: override_size,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion")
    }

    #[test]
    fn proven_document_root_font_size_drives_rem_media_and_is_recorded() {
        let expanded = expand_root_font_model(390.0, vec![font_style(13.0, None)], None);
        assert_eq!(
            expanded
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.root_font_size.as_ref())
                .map(|length| (length.value, length.unit)),
            Some((13.0, sm::LengthUnit::Px))
        );
        let root = root_component(&expanded.model).root.clone();
        let sm::Node::Element(root) = root else {
            panic!("the proven 30rem width query must select the element arm: {root:?}");
        };
        assert_eq!(root.tag, "strong");
    }

    #[test]
    fn viewport_conditional_root_font_size_selects_the_matching_declaration() {
        let conditional = sm::Condition {
            min_width: Some(sm::Length {
                value: 768.0,
                unit: sm::LengthUnit::Px,
            }),
            max_width: None,
            interaction: None,
            color_scheme: None,
            expr: None,
            equals: None,
        };
        let small = expand_root_font_model(
            390.0,
            vec![
                font_style(12.0, None),
                font_style(13.0, Some(conditional.clone())),
            ],
            None,
        );
        let large = expand_root_font_model(
            800.0,
            vec![font_style(12.0, None), font_style(13.0, Some(conditional))],
            None,
        );
        assert_eq!(
            small
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.root_font_size.as_ref())
                .map(|length| length.value),
            Some(12.0)
        );
        assert_eq!(
            large
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.root_font_size.as_ref())
                .map(|length| length.value),
            Some(13.0)
        );
    }

    #[test]
    fn explicit_root_font_size_override_wins_over_the_model() {
        let expanded = expand_root_font_model(390.0, vec![font_style(13.0, None)], Some(15.0));
        assert_eq!(
            expanded
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.root_font_size.as_ref())
                .map(|length| length.value),
            Some(15.0)
        );
        let root = root_component(&expanded.model).root.clone();
        let sm::Node::Element(root) = root else {
            panic!("the explicit 15px root must make 30rem false at 390px: {root:?}");
        };
        assert_eq!(root.tag, "em");
    }

    #[test]
    fn proven_document_color_scheme_is_recorded_additively() {
        let expanded = expand_root_font_model(
            390.0,
            vec![font_style(13.0, None), color_scheme_style("dark", None)],
            None,
        );
        assert_eq!(
            expanded
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.color_scheme),
            Some(sm::ColorScheme::Dark)
        );
    }

    #[test]
    fn static_assets_are_inputs_and_asset_references_are_resolved() {
        let sha = "a".repeat(64);
        let inputs = json!({
            "defaultState":"default",
            "states":{"default":{
                "slots":{"row":{"$asset":sha}},
                "expressions":{"nested":{"items":[{"$asset":sha}]}},
            }},
            "assets":{sha.clone():{
                "path":"public/data/row.json",
                "sha256":sha,
                "encoding":"json",
                "value":{"name":"proven","items":[1,2]}
            }}
        });
        let values = input_values(&inputs, Some("default")).expect("inputs");
        assert_eq!(values.slots["row"]["name"], json!("proven"));
        assert_eq!(
            values.expressions["nested"]["items"][0]["items"],
            json!([1, 2])
        );
        assert_eq!(values.assets[&sha]["name"], json!("proven"));
        assert!(values.exact_slots["row"].exact);
        assert!(
            values.exact_expressions["nested"].object["items"].array[0].exact,
            "nested asset references keep exact immutable JSON semantics"
        );

        let missing = json!({
            "states":{"default":{"slots":{"row":{"$asset":"b".repeat(64)}}}}
        });
        assert!(input_values(&missing, Some("default")).is_err());
    }

    #[test]
    fn static_asset_slot_initial_expands_from_hydrated_inputs() {
        let sha = "b".repeat(64);
        let mut data = slot("root", "data", "external");
        data["initial"] = json!({
            "kind":"staticAsset",
            "path":"public/data/row.json",
            "sha256":sha,
        });
        let root = component(
            "root",
            element(
                "root@0",
                "div",
                vec![text(
                    "root@1",
                    vec![
                        json!({"kind":"index","object":slot_expr("root","data"),"key":{"kind":"literal","value":"name"}}),
                    ],
                )],
            ),
            vec![data],
        );
        let source = model(vec![root]);
        let mut values = InputValues::default();
        values
            .assets
            .insert(sha, json!({"name":"proven static row","items":[1,2]}));
        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "root".into(),
                values,
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("expansion");
        let json = serde_json::to_value(&expanded.model)
            .expect("json")
            .to_string();
        assert!(json.contains("proven static row"));
    }

    #[test]
    fn themed_or_unproven_document_color_scheme_stays_absent() {
        let themed = sm::Condition {
            min_width: None,
            max_width: None,
            interaction: None,
            color_scheme: Some(sm::ColorScheme::Dark),
            expr: None,
            equals: None,
        };
        let expanded = expand_root_font_model(
            390.0,
            vec![
                font_style(13.0, None),
                color_scheme_style("dark", Some(themed)),
            ],
            None,
        );
        assert_eq!(
            expanded
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.color_scheme),
            None
        );
        let normal = expand_root_font_model(
            390.0,
            vec![font_style(13.0, None), color_scheme_style("normal", None)],
            None,
        );
        assert_eq!(
            normal
                .model
                .document_style
                .as_ref()
                .and_then(|document| document.color_scheme),
            None
        );
    }

    fn program_text_model(program: sm::Expr) -> sm::SourceModel {
        let program = serde_json::to_value(program).expect("program json");
        model(vec![component(
            "root",
            text("root@0", vec![program]),
            vec![slot("root", "items", "external")],
        )])
    }

    fn expanded_text(expanded: &ExpandedModel) -> String {
        serde_json::to_string(&root_component(&expanded.model).root).expect("root json")
    }

    fn binding(name: &str) -> sm::Expr {
        sm::Expr::Binding {
            name: name.into(),
            path: vec![],
        }
    }

    fn number(value: f64) -> sm::Expr {
        sm::Expr::Literal {
            value: serde_json::Number::from_f64(value).expect("finite").into(),
        }
    }

    fn text_literal(value: &str) -> sm::Expr {
        sm::Expr::Literal {
            value: value.into(),
        }
    }

    fn builtin(name: &str, arguments: Vec<sm::Expr>) -> sm::Expr {
        sm::Expr::Builtin {
            name: name.into(),
            arguments,
        }
    }

    #[test]
    fn pure_label_nullish_choice_does_not_evaluate_unproven_fallback() {
        let index = |object: sm::Expr, key: &str| sm::Expr::Index {
            object: Box::new(object),
            key: Box::new(text_literal(key)),
        };
        let detail = sm::Expr::Binary {
            operator: "??".into(),
            left: Box::new(index(binding("run"), "branch")),
            right: Box::new(sm::Expr::Opaque {
                text: "runtimeOnlyVersion(run.version)".into(),
                reads: vec![],
            }),
        };
        let label = sm::Expr::Conditional {
            condition: Box::new(binding("detail")),
            consequent: Box::new(sm::Expr::Binary {
                operator: "+".into(),
                left: Box::new(sm::Expr::Binary {
                    operator: "+".into(),
                    left: Box::new(index(binding("run"), "project")),
                    right: Box::new(text_literal(" · ")),
                }),
                right: Box::new(binding("detail")),
            }),
            alternate: Box::new(index(binding("run"), "project")),
        };
        let function = sm::Expr::Function {
            parameters: vec![sm::BindingPattern::Identifier { name: "run".into() }],
            body: Box::new(sm::Expr::Program {
                statements: vec![
                    sm::ProgramStatement::Declare {
                        pattern: sm::BindingPattern::Identifier {
                            name: "detail".into(),
                        },
                        value: Some(detail),
                        mutable: false,
                    },
                    sm::ProgramStatement::Return { value: Some(label) },
                ],
            }),
        };
        let call = sm::Expr::Call {
            callee: Box::new(function),
            arguments: vec![sm::Expr::Literal {
                value: json!({
                    "project":"example/project",
                    "branch":"stable branch",
                    "version":"★ runtime-only decoration"
                }),
            }],
        };
        let source = program_text_model(call);
        sm::validate(&source).expect("valid pure label model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        assert!(
            expanded_text(&expanded)
                .contains(r#""kind":"literal","value":"example/project · stable branch""#),
            "{}",
            expanded_text(&expanded)
        );
    }

    #[test]
    fn invoke_renders_scalar_pure_function_results() {
        let invoke = json!({
            "kind":"invoke",
            "id":"root@0",
            "callee":{"kind":"function","parameters":[{"kind":"identifier","name":"value"}],"body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"value"},"right":{"kind":"literal","value":" cells"}}},
            "arguments":[{"kind":"literal","value":2}],
            "location":location(),
        });
        let source = model(vec![component("root", invoke, vec![])]);
        sm::validate(&source).expect("valid invoke model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        assert!(
            expanded_text(&expanded).contains(r#""kind":"literal","value":"2 cells""#),
            "{}",
            expanded_text(&expanded)
        );
    }

    #[test]
    fn local_programs_iterate_live_queues_and_mutate_only_local_collections() {
        let program = sm::Expr::Program {
            statements: vec![
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "queue".into(),
                    },
                    value: Some(sm::Expr::Array {
                        items: vec![number(1.0), number(1.0)],
                    }),
                    mutable: false,
                },
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier { name: "out".into() },
                    value: Some(sm::Expr::Array { items: vec![] }),
                    mutable: false,
                },
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "seen".into(),
                    },
                    value: Some(builtin("set", vec![])),
                    mutable: false,
                },
                sm::ProgramStatement::ForOf {
                    pattern: sm::BindingPattern::Identifier {
                        name: "item".into(),
                    },
                    source: binding("queue"),
                    body: vec![
                        sm::ProgramStatement::If {
                            condition: builtin("setHas", vec![binding("seen"), binding("item")]),
                            consequent: vec![sm::ProgramStatement::Continue],
                            alternate: vec![],
                        },
                        sm::ProgramStatement::SetAdd {
                            target: binding("seen"),
                            value: binding("item"),
                        },
                        sm::ProgramStatement::Push {
                            target: binding("out"),
                            values: vec![binding("item")],
                        },
                        sm::ProgramStatement::If {
                            condition: sm::Expr::Binary {
                                operator: "<".into(),
                                left: Box::new(binding("item")),
                                right: Box::new(number(3.0)),
                            },
                            consequent: vec![sm::ProgramStatement::Push {
                                target: binding("queue"),
                                values: vec![sm::Expr::Binary {
                                    operator: "+".into(),
                                    left: Box::new(binding("item")),
                                    right: Box::new(number(1.0)),
                                }],
                            }],
                            alternate: vec![],
                        },
                    ],
                },
                sm::ProgramStatement::Return {
                    value: Some(builtin("join", vec![binding("out"), text_literal("-")])),
                },
            ],
        };
        let source = program_text_model(program);
        sm::validate(&source).expect("valid program model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        assert!(
            expanded_text(&expanded).contains(r#""kind":"literal","value":"1-2-3""#),
            "{}",
            expanded_text(&expanded)
        );
    }

    #[test]
    fn local_program_classic_for_loops_evaluate_with_bounded_updates() {
        let assign = |name: &str, value: sm::Expr| sm::ProgramStatement::Assign {
            name: name.into(),
            value,
        };
        let plus = |left: sm::Expr, right: sm::Expr| sm::Expr::Binary {
            operator: "+".into(),
            left: Box::new(left),
            right: Box::new(right),
        };
        let program = sm::Expr::Program {
            statements: vec![
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "total".into(),
                    },
                    value: Some(number(0.0)),
                    mutable: true,
                },
                sm::ProgramStatement::For {
                    init: vec![sm::ProgramStatement::Declare {
                        pattern: sm::BindingPattern::Identifier { name: "i".into() },
                        value: Some(number(0.0)),
                        mutable: true,
                    }],
                    condition: Some(sm::Expr::Binary {
                        operator: "<".into(),
                        left: Box::new(binding("i")),
                        right: Box::new(number(4.0)),
                    }),
                    update: vec![assign("i", plus(binding("i"), number(1.0)))],
                    body: vec![assign("total", plus(binding("total"), binding("i")))],
                },
                sm::ProgramStatement::Return {
                    value: Some(binding("total")),
                },
            ],
        };
        let source = program_text_model(program);
        sm::validate(&source).expect("valid classic-for model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        assert!(
            expanded_text(&expanded).contains(r#""kind":"literal","value":"6""#),
            "{}",
            expanded_text(&expanded)
        );
    }

    #[test]
    fn string_length_is_a_bounded_member_read() {
        let length = json!({
            "kind":"index",
            "object":{"kind":"literal","value":"item:"},
            "key":{"kind":"literal","value":"length"}
        });
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "data-length": length,
            "data-slice": {
                "kind":"builtin",
                "name":"slice",
                "arguments":[
                    {"kind":"literal","value":"item:target"},
                    {"kind":"index","object":{"kind":"literal","value":"item:"},"key":{"kind":"literal","value":"length"}}
                ]
            }
        });
        let source = model(vec![component("root", root_element, vec![])]);
        sm::validate(&source).expect("valid string length model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("data-length"),
            Some(&sm::Expr::Literal { value: json!(5.0) })
        );
        assert_eq!(
            root.props.get("data-slice"),
            Some(&sm::Expr::Literal {
                value: json!("target")
            })
        );
    }

    #[test]
    fn unary_minus_preserves_infinity_for_bounded_intermediate_values() {
        let negative_infinity = json!({
            "kind":"unary",
            "operator":"-",
            "value":{"kind":"builtin","name":"infinity","arguments":[]}
        });
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "data-sign": {
                "kind":"conditional",
                "condition":{
                    "kind":"binary",
                    "operator":"<",
                    "left":negative_infinity,
                    "right":{"kind":"literal","value":0}
                },
                "consequent":{"kind":"literal","value":"negative"},
                "alternate":{"kind":"literal","value":"other"}
            }
        });
        let source = model(vec![component("root", root_element, vec![])]);
        sm::validate(&source).expect("valid unary model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("data-sign"),
            Some(&sm::Expr::Literal {
                value: json!("negative")
            })
        );
    }

    #[test]
    fn math_extrema_accept_infinity_sentinels() {
        let negative_infinity = json!({
            "kind":"unary",
            "operator":"-",
            "value":{"kind":"builtin","name":"infinity","arguments":[]}
        });
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "data-max": {
                "kind":"builtin",
                "name":"math.max",
                "arguments":[negative_infinity,{"kind":"literal","value":4}]
            },
            "data-min": {
                "kind":"builtin",
                "name":"math.min",
                "arguments":[{"kind":"builtin","name":"infinity","arguments":[]},{"kind":"literal","value":4}]
            }
        });
        let source = model(vec![component("root", root_element, vec![])]);
        sm::validate(&source).expect("valid math extrema model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("data-max"),
            Some(&sm::Expr::Literal { value: json!(4.0) })
        );
        assert_eq!(
            root.props.get("data-min"),
            Some(&sm::Expr::Literal { value: json!(4.0) })
        );
    }

    #[test]
    fn runtime_style_objects_fold_dynamic_dimensions_and_transforms() {
        let plus = |left: Value, right: Value| json!({"kind":"binary","operator":"+","left":left,"right":right});
        let x = json!({"kind":"slot","slot":"root.x"});
        let y = json!({"kind":"slot","slot":"root.y"});
        let transform = plus(
            plus(
                plus(
                    plus(
                        json!({"kind":"literal","value":""}),
                        json!({"kind":"literal","value":"translate("}),
                    ),
                    x.clone(),
                ),
                json!({"kind":"literal","value":"px, "}),
            ),
            plus(y.clone(), json!({"kind":"literal","value":"px)"})),
        );
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "style": {
                "kind":"conditional",
                "condition":{"kind":"slot","slot":"root.x"},
                "consequent":{
                    "kind":"object",
                    "properties":{
                        "width":{"kind":"literal","value":"320px"},
                        "height":plus(x, json!({"kind":"literal","value":20})),
                        "transform":transform,
                    }
                },
                "alternate":{"kind":"undefined"}
            }
        });
        let source = model(vec![component(
            "root",
            root_element,
            vec![slot("root", "x", "prop"), slot("root", "y", "prop")],
        )]);
        sm::validate(&source).expect("valid dynamic style model");
        let mut slots = BTreeMap::new();
        slots.insert("root.x".to_owned(), json!(12));
        slots.insert("root.y".to_owned(), json!(34));
        let expanded = expand(&source, slots).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert!(root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Width
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 320.0)
        }));
        assert!(root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Height
                && matches!(&declaration.value, sm::StyleValue::Length { value, .. } if *value == 32.0)
        }));
        assert!(root.style.iter().any(|declaration| {
            declaration.property == sm::StyleProperty::Transform
                && matches!(&declaration.value, sm::StyleValue::Transforms { operations } if operations.iter().any(|operation| {
                    matches!(operation, sm::TransformOperation::Translate(translate)
                        if translate.translate.x.value == 12.0 && translate.translate.y.value == 34.0)
                }))
        }));
    }

    #[test]
    fn dynamic_transform_operations_follow_paint_order() {
        let plus = |left: Value, right: Value| json!({"kind":"binary","operator":"+","left":left,"right":right});
        let transform = plus(
            plus(
                json!({"kind":"literal","value":"translate("}),
                json!({"kind":"slot","slot":"root.x"}),
            ),
            json!({"kind":"literal","value":"px, 4px) scale(0.5)"}),
        );
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "style": {"kind":"object","properties":{"transform":transform}}
        });
        let source = model(vec![component(
            "root",
            root_element,
            vec![slot("root", "x", "prop")],
        )]);
        sm::validate(&source).expect("valid model");
        let mut slots = BTreeMap::new();
        slots.insert("root.x".to_owned(), json!(12));
        let expanded = expand(&source, slots).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let declaration = root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::Transform)
            .expect("transform declaration");
        let sm::StyleValue::Transforms { operations } = &declaration.value else {
            panic!("expected transforms")
        };
        assert!(
            matches!(operations.first(), Some(sm::TransformOperation::Scale(_))),
            "scale paints before the written translate: {operations:?}"
        );
        assert!(
            matches!(
                operations.last(),
                Some(sm::TransformOperation::Translate(_))
            ),
            "translate is the outermost operation: {operations:?}"
        );
    }

    #[test]
    fn runtime_style_replacements_drop_incomplete_cascade_evidence() {
        let mut root_element = element("root@0", "path", vec![]);
        root_element["props"] = json!({
            "style": {
                "kind":"object",
                "properties":{"opacity":{"kind":"literal","value":0.4},"stroke":{"kind":"literal","value":"var(--primary)"},"strokeWidth":{"kind":"literal","value":4},"motionPath":{"kind":"object","properties":{}}}
            }
        });
        root_element["style"] = json!([{
            "property":"opacity",
            "value":{"kind":"unresolved","text":"opacity:0.2","reason":"Cannot prove the winning built CSS cascade"},
            "cascade":{"candidateSetId":"c000001","cssProperty":"opacity","proof":"definition-local-incomplete"},
            "from":{"syntax":"stylesheet","text":"opacity:0.2","location":location()},
        }]);
        root_element["unresolvedStyle"] = json!([
            {"syntax":"inline","text":"stroke: edge.stroke","reason":"Unsupported style syntax","location":location()},
            {"syntax":"inline","text":"strokeWidth: edge.strokeWidth","reason":"Unsupported style syntax","location":location()},
            {"syntax":"inline","text":"opacity: edge.opacity","reason":"Unsupported style syntax","location":location()},
            {"syntax":"inline","text":"motionPath: edge.motionPath","reason":"Unsupported style syntax","location":location()},
        ]);
        let source = model(vec![component("root", root_element, vec![])]);
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let opacity = root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::Opacity)
            .expect("opacity declaration");
        assert!(matches!(
            opacity.value,
            sm::StyleValue::Number { value } if value == 0.4
        ));
        assert_eq!(opacity.cascade, None);
        let style_prop = serde_json::to_string(root.props.get("style").expect("style prop"))
            .expect("style prop json");
        assert!(style_prop.contains("stroke"), "{style_prop}");
        assert!(style_prop.contains("strokeWidth"), "{style_prop}");
        assert!(
            !root
                .unresolved_style
                .iter()
                .any(|entry| entry.text.starts_with("strokeWidth:")),
            "a proven scalar inline value resolves its extraction fallback: {:?}",
            root.unresolved_style
        );
        assert!(
            root.unresolved_style
                .iter()
                .any(|entry| entry.text.starts_with("motionPath:")),
            "a non-scalar object value must keep its extraction fallback: {:?}",
            root.unresolved_style
        );
    }

    #[test]
    fn proven_runtime_class_and_style_objects_replace_extraction_fallbacks() {
        let mut root_element = element("root@0", "div", vec![]);
        root_element["props"] = json!({
            "className":{"kind":"conditional","condition":{"kind":"literal","value":false},"consequent":{"kind":"literal","value":"reference-frame"},"alternate":{"kind":"literal","value":"image-frame"}},
            "style":{"kind":"object","properties":{"aspectRatio":{"kind":"literal","value":"1280 / 872"}}}
        });
        root_element["unresolvedStyle"] = json!([
            {"syntax":"class","text":"className={sourceCard ? \"reference-frame\" : \"image-frame\"}","reason":"Unsupported style syntax","location":location()},
            {"syntax":"inline","text":"style={{ aspectRatio: \"1280 / 872\" }}","reason":"Unsupported style syntax","location":location()},
        ]);
        let source = model(vec![component("root", root_element, vec![])]);
        sm::validate(&source).expect("valid runtime class and style model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            root.props.get("className"),
            Some(&sm::Expr::Literal {
                value: json!("image-frame")
            })
        );
        let aspect = root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::AspectRatio)
            .expect("aspect-ratio declaration");
        assert!(matches!(
            aspect.value,
            sm::StyleValue::Number { value } if (value - (1280.0 / 872.0)).abs() < 0.000001
        ));
        assert!(root.unresolved_style.is_empty());
    }

    #[test]
    fn local_program_mutation_of_inputs_stays_unproven() {
        let call = sm::Expr::Call {
            callee: Box::new(sm::Expr::Function {
                parameters: vec![sm::BindingPattern::Identifier {
                    name: "items".into(),
                }],
                body: Box::new(sm::Expr::Program {
                    statements: vec![
                        sm::ProgramStatement::Push {
                            target: binding("items"),
                            values: vec![number(2.0)],
                        },
                        sm::ProgramStatement::Return {
                            value: Some(text_literal("mutated")),
                        },
                    ],
                }),
            }),
            arguments: vec![sm::Expr::Slot {
                slot: "root.items".into(),
                path: vec![],
            }],
        };
        let source = program_text_model(call);
        sm::validate(&source).expect("valid escape model");
        let mut slots = BTreeMap::new();
        slots.insert("root.items".to_owned(), json!([1]));
        let expanded = expand(&source, slots).expect("expansion");
        assert!(!expanded_text(&expanded).contains("mutated"));
        assert_eq!(expanded.report.placeholders, 1);
    }

    #[test]
    fn local_program_loops_are_step_bounded_and_deterministic() {
        let program = sm::Expr::Program {
            statements: vec![
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "queue".into(),
                    },
                    value: Some(sm::Expr::Array {
                        items: vec![number(1.0)],
                    }),
                    mutable: false,
                },
                sm::ProgramStatement::ForOf {
                    pattern: sm::BindingPattern::Identifier {
                        name: "item".into(),
                    },
                    source: binding("queue"),
                    body: vec![sm::ProgramStatement::Push {
                        target: binding("queue"),
                        values: vec![binding("item")],
                    }],
                },
                sm::ProgramStatement::Return {
                    value: Some(text_literal("done")),
                },
            ],
        };
        let source = program_text_model(program.clone());
        sm::validate(&source).expect("valid bounded model");
        let first = expand(&source, BTreeMap::new()).expect("first expansion");
        let second = expand(&source, BTreeMap::new()).expect("second expansion");
        assert_eq!(first.report.placeholders, 1);
        assert_eq!(second.report.placeholders, 1);
        assert_eq!(
            serde_json::to_string(&first.model).expect("first json"),
            serde_json::to_string(&second.model).expect("second json")
        );
    }

    #[test]
    fn local_program_callbacks_observe_live_captured_map_mutation() {
        let xy = |x: f64, y: f64| {
            let mut properties = BTreeMap::new();
            properties.insert("x".to_owned(), number(x));
            properties.insert("y".to_owned(), number(y));
            sm::Expr::Object { properties }
        };
        let get = |target: sm::Expr, key: sm::Expr| builtin("get", vec![target, key]);
        let index_x = |value: sm::Expr| sm::Expr::Index {
            object: Box::new(value),
            key: Box::new(text_literal("x")),
        };
        let pair = |key: &str, value: sm::Expr| sm::Expr::Array {
            items: vec![text_literal(key), value],
        };
        let callback_body = sm::Expr::Program {
            statements: vec![
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "offset".into(),
                    },
                    value: Some(get(binding("offsets"), binding("id"))),
                    mutable: false,
                },
                sm::ProgramStatement::ForOf {
                    pattern: sm::BindingPattern::Identifier {
                        name: "child".into(),
                    },
                    source: get(binding("children"), binding("id")),
                    body: vec![
                        sm::ProgramStatement::Declare {
                            pattern: sm::BindingPattern::Identifier {
                                name: "local".into(),
                            },
                            value: Some(get(binding("offsets"), binding("child"))),
                            mutable: false,
                        },
                        sm::ProgramStatement::MapSet {
                            target: binding("offsets"),
                            key: binding("child"),
                            value: {
                                let mut properties = BTreeMap::new();
                                properties.insert(
                                    "x".to_owned(),
                                    sm::Expr::Binary {
                                        operator: "+".into(),
                                        left: Box::new(index_x(binding("offset"))),
                                        right: Box::new(index_x(binding("local"))),
                                    },
                                );
                                properties.insert(
                                    "y".to_owned(),
                                    sm::Expr::Binary {
                                        operator: "+".into(),
                                        left: Box::new(index_x(binding("offset"))),
                                        right: Box::new(index_x(binding("local"))),
                                    },
                                );
                                sm::Expr::Object { properties }
                            },
                        },
                    ],
                },
                sm::ProgramStatement::Return {
                    value: Some(index_x(get(binding("offsets"), binding("id")))),
                },
            ],
        };
        let program = sm::Expr::Program {
            statements: vec![
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "offsets".into(),
                    },
                    value: Some(builtin("map.create", vec![])),
                    mutable: false,
                },
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "children".into(),
                    },
                    value: Some(builtin(
                        "map.create",
                        vec![sm::Expr::Array {
                            items: vec![
                                pair(
                                    "a",
                                    sm::Expr::Array {
                                        items: vec![text_literal("b")],
                                    },
                                ),
                                pair("b", sm::Expr::Array { items: vec![] }),
                            ],
                        }],
                    )),
                    mutable: false,
                },
                sm::ProgramStatement::MapSet {
                    target: binding("offsets"),
                    key: text_literal("a"),
                    value: xy(1.0, 1.0),
                },
                sm::ProgramStatement::MapSet {
                    target: binding("offsets"),
                    key: text_literal("b"),
                    value: xy(2.0, 2.0),
                },
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "nodes".into(),
                    },
                    value: Some(builtin(
                        "map",
                        vec![
                            sm::Expr::Array {
                                items: vec![text_literal("a"), text_literal("b")],
                            },
                            sm::Expr::Function {
                                parameters: vec![sm::BindingPattern::Identifier {
                                    name: "id".into(),
                                }],
                                body: Box::new(callback_body),
                            },
                        ],
                    )),
                    mutable: false,
                },
                sm::ProgramStatement::Return {
                    value: Some(builtin("join", vec![binding("nodes"), text_literal(",")])),
                },
            ],
        };
        let source = program_text_model(program);
        sm::validate(&source).expect("valid capture model");
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        assert!(
            expanded_text(&expanded).contains(r#""kind":"literal","value":"1,3""#),
            "{}",
            expanded_text(&expanded)
        );
    }
    fn empty_built_css_cascade() -> sm::BuiltCssCascade {
        sm::BuiltCssCascade {
            version: 1,
            support_baseline: None,
            layers: Vec::new(),
            rules: Vec::new(),
            registered_properties: Vec::new(),
            keyframes: Vec::new(),
            candidate_sets: Vec::new(),
            match_limits: Vec::new(),
            unknown_sheets: Vec::new(),
        }
    }

    fn find_element<'a>(node: &'a sm::Node, tag: &str) -> Option<&'a sm::Element> {
        match node {
            sm::Node::Element(element) => {
                if element.tag == tag {
                    return Some(element);
                }
                element
                    .children
                    .iter()
                    .find_map(|child| find_element(child, tag))
            }
            sm::Node::Layer(layer) => layer
                .children
                .iter()
                .find_map(|child| find_element(child, tag)),
            sm::Node::Fragment(fragment) => fragment
                .children
                .iter()
                .find_map(|child| find_element(child, tag)),
            sm::Node::Instance(instance) => instance
                .children
                .iter()
                .find_map(|child| find_element(child, tag)),
            sm::Node::Branch(branch) => branch
                .arms
                .iter()
                .flat_map(|arm| arm.children.iter())
                .find_map(|child| find_element(child, tag)),
            sm::Node::List(list) => list
                .children
                .iter()
                .find_map(|child| find_element(child, tag)),
            sm::Node::RenderFunction(function) => function
                .children
                .iter()
                .find_map(|child| find_element(child, tag)),
            sm::Node::CreateElement(create) => create
                .children
                .iter()
                .find_map(|child| find_element(child, tag)),
            sm::Node::Text(_)
            | sm::Node::Outlet(_)
            | sm::Node::Invoke(_)
            | sm::Node::Placeholder(_) => None,
        }
    }

    fn style_value(element: &sm::Element, property: sm::StyleProperty) -> &sm::StyleValue {
        &element
            .style
            .iter()
            .find(|declaration| declaration.property == property)
            .unwrap_or_else(|| panic!("missing {property:?} on {}", element.tag))
            .value
    }

    fn built_css_source(text: &str) -> sm::StyleSource {
        sm::StyleSource {
            syntax: sm::StyleSyntax::Stylesheet,
            text: text.into(),
            location: serde_json::from_value(location()).expect("location"),
        }
    }

    fn transform_origin_rule(id: &str, order: u32, value: &str) -> sm::BuiltCssRule {
        let (selector_ast, specificity, match_limits) = dui_css::parse_selector("div");
        let text = format!("transform-origin: {value}");
        sm::BuiltCssRule {
            id: id.into(),
            selector: "div".into(),
            selector_ast,
            specificity,
            layer: None,
            source_order: order,
            important: false,
            when: Vec::new(),
            containers: Vec::new(),
            match_limits: match_limits.into_iter().collect(),
            declarations: vec![dui_css::expand_declaration(
                "transform-origin",
                value,
                false,
                built_css_source(&text),
            )],
        }
    }

    fn built_css_rule_with_declarations(
        id: &str,
        order: u32,
        declarations: &[(&str, &str)],
    ) -> sm::BuiltCssRule {
        let (selector_ast, specificity, match_limits) = dui_css::parse_selector("div");
        sm::BuiltCssRule {
            id: id.into(),
            selector: "div".into(),
            selector_ast,
            specificity,
            layer: None,
            source_order: order,
            important: false,
            when: Vec::new(),
            containers: Vec::new(),
            match_limits: match_limits.into_iter().collect(),
            declarations: declarations
                .iter()
                .map(|(name, value)| {
                    dui_css::expand_declaration(
                        name,
                        value,
                        false,
                        built_css_source(&format!("{name}: {value}")),
                    )
                })
                .collect(),
        }
    }

    fn built_css_rule(id: &str, order: u32, name: &str, value: &str) -> sm::BuiltCssRule {
        built_css_rule_with_declarations(id, order, &[(name, value)])
    }

    fn custom_property_rule(id: &str, order: u32, name: &str, value: &str) -> sm::BuiltCssRule {
        built_css_rule(id, order, name, value)
    }

    fn expand_with_built_css_rules(rules: Vec<sm::BuiltCssRule>) -> ExpandedModel {
        let mut source = model(vec![component(
            "root",
            element("root@0", "div", vec![]),
            vec![],
        )]);
        source.extractor.name = "dui-lang-html".into();
        source.built_css_cascade = Some(sm::BuiltCssCascade {
            version: 1,
            support_baseline: None,
            layers: Vec::new(),
            candidate_sets: vec![sm::BuiltCssCandidateSet {
                id: "expanded-element-candidates".into(),
                rule_ids: rules.iter().map(|rule| rule.id.clone()).collect(),
            }],
            registered_properties: Vec::new(),
            keyframes: Vec::new(),
            rules,
            match_limits: Vec::new(),
            unknown_sheets: Vec::new(),
        });
        expand(&source, BTreeMap::new()).expect("expansion")
    }

    fn length_parts(value: &sm::StyleValue) -> (f64, sm::LengthUnit) {
        let sm::StyleValue::Length { value, unit } = value else {
            panic!("expected length: {value:?}")
        };
        (*value, *unit)
    }

    #[test]
    fn built_word_break_inherits_and_unsupported_values_stay_unresolved() {
        // `keep-all` is applied by the shared layout; `auto-phrase` needs a phrase
        // segmenter and stays unresolved.
        for value in ["break-all", "normal", "keep-all", "auto-phrase"] {
            let mut source = model(vec![component(
                "root",
                element("root@0", "div", vec![element("root@1", "span", vec![])]),
                vec![],
            )]);
            source.extractor.name = "dui-lang-html".into();
            let rule = custom_property_rule("break", 1, "word-break", value);
            source.built_css_cascade = Some(sm::BuiltCssCascade {
                candidate_sets: vec![sm::BuiltCssCandidateSet {
                    id: "expanded-element-candidates".into(),
                    rule_ids: vec![rule.id.clone()],
                }],
                rules: vec![rule],
                ..empty_built_css_cascade()
            });
            let expanded = expand(&source, BTreeMap::new()).expect("expansion");
            let root = &root_component(&expanded.model).root;
            let child = find_element(root, "span").expect("child");
            let inherited = style_value(child, sm::StyleProperty::WordBreak);
            if value == "auto-phrase" {
                assert!(matches!(inherited, sm::StyleValue::Unresolved { .. }));
            } else {
                assert!(
                    matches!(inherited, sm::StyleValue::Keyword { value: actual } if actual == value)
                );
            }
        }
    }

    #[test]
    fn built_length_math_winner_stays_a_typed_expression() {
        let expanded = expand_with_built_css_rules(vec![built_css_rule(
            "width-math",
            0,
            "width",
            "min(16rem, calc((100vw - 100%) / 2 - 10px))",
        )]);
        let root = &root_component(&expanded.model).root;
        let root = find_element(root, "div").expect("root element");
        let value = style_value(root, sm::StyleProperty::Width);
        let sm::StyleValue::LengthExpression { expression } = value else {
            panic!("expected typed width expression: {value:?}");
        };
        assert!(matches!(expression, sm::LengthExpressionNode::Min { .. }));
    }

    #[test]
    fn transform_origin_cascade_winner_projects_both_model_axes() {
        let expanded = expand_with_built_css_rules(vec![
            transform_origin_rule("r0", 0, "left top"),
            transform_origin_rule("r1", 1, "25% 10px"),
        ]);
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            length_parts(style_value(root, sm::StyleProperty::TransformOriginX)),
            (25.0, sm::LengthUnit::Percent)
        );
        assert_eq!(
            length_parts(style_value(root, sm::StyleProperty::TransformOriginY)),
            (10.0, sm::LengthUnit::Px)
        );
    }

    #[test]
    fn transform_origin_cascade_projects_keyword_and_three_value_forms() {
        let expanded = expand_with_built_css_rules(vec![transform_origin_rule(
            "r-origin",
            0,
            "right 20% 5px",
        )]);
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            length_parts(style_value(root, sm::StyleProperty::TransformOriginX)),
            (100.0, sm::LengthUnit::Percent)
        );
        assert_eq!(
            length_parts(style_value(root, sm::StyleProperty::TransformOriginY)),
            (20.0, sm::LengthUnit::Percent)
        );
    }

    #[test]
    fn transform_origin_custom_property_substitution_projects_both_axes() {
        let expanded = expand_with_built_css_rules(vec![
            custom_property_rule("r0", 0, "--origin", "right 20%"),
            transform_origin_rule("r1", 1, "var(--origin)"),
        ]);
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        assert_eq!(
            length_parts(style_value(root, sm::StyleProperty::TransformOriginX)),
            (100.0, sm::LengthUnit::Percent)
        );
        assert_eq!(
            length_parts(style_value(root, sm::StyleProperty::TransformOriginY)),
            (20.0, sm::LengthUnit::Percent)
        );
    }

    #[test]
    fn transform_origin_calc_projects_as_a_typed_length_expression() {
        let expanded = expand_with_built_css_rules(vec![transform_origin_rule(
            "r-origin",
            0,
            "calc(100% - 10px)",
        )]);
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root must be an element")
        };
        let sm::StyleValue::LengthExpression { expression } =
            style_value(root, sm::StyleProperty::TransformOriginX)
        else {
            panic!("TransformOriginX must be a typed length expression")
        };
        let sm::LengthExpressionNode::Sum { terms } = expression else {
            panic!("the calc sum must be preserved")
        };
        assert_eq!(terms.len(), 2, "the 100% term and the negated 10px term");
        assert!(
            matches!(
                terms[0],
                sm::LengthExpressionNode::Dimension {
                    value: 100.0,
                    unit: sm::LengthUnit::Percent
                }
            ),
            "the first term is the 100% dimension"
        );
    }

    fn background_values_by_property(
        element: &sm::Element,
    ) -> Vec<(sm::StyleProperty, sm::StyleValue)> {
        [
            sm::StyleProperty::Background,
            sm::StyleProperty::FillLayers,
            sm::StyleProperty::BackgroundClip,
            sm::StyleProperty::DotRadius,
            sm::StyleProperty::DotColor,
            sm::StyleProperty::TileWidth,
            sm::StyleProperty::TileHeight,
        ]
        .iter()
        .filter_map(|property| {
            element
                .style
                .iter()
                .find(|declaration| declaration.property == *property)
                .map(|declaration| (*property, declaration.value.clone()))
        })
        .collect()
    }

    fn expand_inline_style_object(properties: serde_json::Value) -> sm::Element {
        let mut inline_element = element("root@0", "div", vec![]);
        inline_element["props"] = json!({
            "style":{"kind":"object","properties":properties}
        });
        let inline_source = model(vec![component("root", inline_element, vec![])]);
        let inline_expanded = expand(&inline_source, BTreeMap::new()).expect("expansion");
        let sm::Node::Element(root) = &root_component(&inline_expanded.model).root else {
            panic!("inline root must be an element")
        };
        root.clone()
    }

    #[test]
    fn runtime_background_matches_equivalent_stylesheet_declaration() {
        for (inline_key, css_property, raw) in [
            ("background", "background", "rgb(17, 24, 39)"),
            (
                "background",
                "background",
                "linear-gradient(to right, #ff0000, #0000ff) rgb(17, 24, 39)",
            ),
            ("backgroundImage", "background-image", "none"),
        ] {
            let inline_root = expand_inline_style_object(json!({
                inline_key:{"kind":"literal","value":raw}
            }));
            let sheet_expanded =
                expand_with_built_css_rules(vec![built_css_rule("r0", 0, css_property, raw)]);
            let sm::Node::Element(sheet_root) = &root_component(&sheet_expanded.model).root else {
                panic!("stylesheet root must be an element")
            };
            let inline_values = background_values_by_property(&inline_root);
            assert_eq!(
                inline_values,
                background_values_by_property(sheet_root),
                "{css_property}: {raw}"
            );
            let inline_value = |property| {
                inline_values
                    .iter()
                    .find(|(candidate, _)| *candidate == property)
                    .map(|(_, value)| value)
            };
            match raw {
                "rgb(17, 24, 39)" => {
                    assert!(matches!(
                        inline_value(sm::StyleProperty::Background),
                        Some(sm::StyleValue::Color { value, .. }) if value == "#111827"
                    ));
                    assert!(matches!(
                        inline_value(sm::StyleProperty::FillLayers),
                        Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
                    ));
                }
                "linear-gradient(to right, #ff0000, #0000ff) rgb(17, 24, 39)" => {
                    assert!(matches!(
                        inline_value(sm::StyleProperty::FillLayers),
                        Some(sm::StyleValue::FillLayers { layers })
                            if matches!(layers.as_slice(), [layer] if matches!(layer.paint, sm::FillPaint::LinearGradient { .. }))
                    ));
                }
                "none" => {
                    assert!(inline_value(sm::StyleProperty::Background).is_none());
                    assert!(matches!(
                        inline_value(sm::StyleProperty::FillLayers),
                        Some(sm::StyleValue::FillLayers { layers }) if layers.is_empty()
                    ));
                }
                _ => {}
            }
        }
    }

    #[test]
    fn runtime_replaced_content_fit_and_position_reach_the_model() {
        let inline_root = expand_inline_style_object(json!({
            "objectFit":{"kind":"literal","value":"cover"},
            "objectPosition":{"kind":"literal","value":"right 10px bottom 20px"}
        }));
        let fit = inline_root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentFit)
            .expect("missing replacedContentFit");
        assert!(matches!(
            fit.value,
            sm::StyleValue::Keyword { ref value } if value == "cover"
        ));
        let position = inline_root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::ReplacedContentPosition)
            .expect("missing replacedContentPosition");
        let sm::StyleValue::Position { x, y } = &position.value else {
            panic!(
                "replacedContentPosition must be typed: {:?}",
                position.value
            )
        };
        assert_eq!(x.alignment, 1.0);
        assert!(matches!(
            x.offset,
            Some(sm::Length { value, unit: sm::LengthUnit::Px }) if value == -10.0
        ));
        assert_eq!(y.alignment, 1.0);
        assert!(matches!(
            y.offset,
            Some(sm::Length { value, unit: sm::LengthUnit::Px }) if value == -20.0
        ));
    }

    #[test]
    fn runtime_background_longhands_match_equivalent_stylesheet_block() {
        let image = "radial-gradient(#cecece 0.8px, transparent 0.8px)";
        let size = "20px 20px";
        let inline_root = expand_inline_style_object(json!({
            "backgroundImage":{"kind":"literal","value":image},
            "backgroundSize":{"kind":"literal","value":size}
        }));
        let sheet_expanded = expand_with_built_css_rules(vec![built_css_rule_with_declarations(
            "r0",
            0,
            &[("background-image", image), ("background-size", size)],
        )]);
        let sm::Node::Element(sheet_root) = &root_component(&sheet_expanded.model).root else {
            panic!("stylesheet root must be an element")
        };
        assert_eq!(
            background_values_by_property(&inline_root),
            background_values_by_property(sheet_root)
        );
    }

    #[test]
    fn runtime_border_image_parts_compose_into_one_value() {
        let value = |object: serde_json::Value| {
            let root = expand_inline_style_object(object);
            root.style
                .iter()
                .find(|declaration| declaration.property == sm::StyleProperty::BorderImage)
                .map(|declaration| declaration.value.clone())
        };
        // A numeric slice is the unitless number a runtime passes through.
        let Some(sm::StyleValue::NineSlice { slice, .. }) = value(json!({
            "borderImageSource":{"kind":"literal","value":"url(frame.png)"},
            "borderImageSlice":{"kind":"literal","value":30}
        })) else {
            panic!("nine slice")
        };
        assert_eq!(slice.top, sm::NineSliceAmount::Number(30.0));
        let Some(sm::StyleValue::NineSlice { slice, repeat, .. }) = value(json!({
            "borderImage":{"kind":"literal","value":"url(frame.png) 30 round"}
        })) else {
            panic!("nine slice")
        };
        assert_eq!(slice.left, sm::NineSliceAmount::Number(30.0));
        assert_eq!(repeat.x, sm::NineSliceRepeat::Round);
        assert!(matches!(
            value(json!({
                "borderImage":{"kind":"literal","value":"url(frame.png) 30"},
                "borderImageWidth":{"kind":"literal","value":"2"}
            })),
            Some(sm::StyleValue::Unresolved { .. })
        ));
    }

    #[test]
    fn a_runtime_mask_box_image_composes_into_one_mask_border() {
        let declarations = |object: serde_json::Value| {
            let root = expand_inline_style_object(object);
            root.style
                .iter()
                .filter(|declaration| declaration.property == sm::StyleProperty::MaskBorder)
                .map(|declaration| declaration.value.clone())
                .collect::<Vec<_>>()
        };
        let composed = declarations(json!({
            "WebkitMaskBoxImage":{"kind":"literal","value":"url(a.png)"}
        }));
        let [sm::StyleValue::NineSlice { fill, width, .. }] = composed.as_slice() else {
            panic!("one mask border: {composed:?}")
        };
        assert!(*fill);
        assert_eq!(
            width.top,
            sm::NineSliceAmount::Keyword(sm::NineSliceKeyword::Auto)
        );
        // The part keywords of the expanded shorthand no longer overwrite the value.
        assert!(matches!(
            declarations(json!({
                "WebkitMaskBoxImage":{"kind":"literal","value":"url(a.png) 10 / 4px round"}
            }))
            .as_slice(),
            [sm::StyleValue::NineSlice { .. }]
        ));
    }

    #[test]
    fn a_runtime_corner_writes_both_radii() {
        let root = expand_inline_style_object(json!({
            "borderRadius":{"kind":"literal","value":"30px / 10px"},
            "borderTopLeftRadius":{"kind":"literal","value":5}
        }));
        let value = |property| {
            let mut declarations = root.style.iter().rev();
            declarations
                .find(|declaration| declaration.property == property)
                .map(|declaration| declaration.value.clone())
        };
        let px = |value| {
            Some(sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Px,
            })
        };
        let auto = Some(sm::StyleValue::Keyword {
            value: "auto".into(),
        });
        assert_eq!(value(sm::StyleProperty::BorderTopRightRadius), px(30.0));
        assert_eq!(value(sm::StyleProperty::BorderTopRightRadiusY), px(10.0));
        assert_eq!(value(sm::StyleProperty::BorderTopLeftRadius), px(5.0));
        assert_eq!(value(sm::StyleProperty::BorderTopLeftRadiusY), auto);
    }

    #[test]
    fn a_runtime_logical_corner_shape_sets_no_physical_corner() {
        let root = expand_inline_style_object(json!({
            "borderRadius":{"kind":"literal","value":"20px"},
            "cornerStartStartShape":{"kind":"literal","value":"bevel"}
        }));
        for property in [
            sm::StyleProperty::CornerTopLeftShape,
            sm::StyleProperty::CornerTopRightShape,
            sm::StyleProperty::CornerBottomRightShape,
            sm::StyleProperty::CornerBottomLeftShape,
        ] {
            let value = root
                .style
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| &declaration.value);
            assert!(
                matches!(value, None | Some(sm::StyleValue::Unresolved { .. })),
                "{property:?}: {value:?}"
            );
        }
    }

    #[test]
    fn background_longhands_from_separate_rules_apply_to_the_winning_image() {
        let fill = |rules: &[(&str, &str)]| {
            let expanded = expand_with_built_css_rules(
                rules
                    .iter()
                    .enumerate()
                    .map(|(index, rule)| {
                        built_css_rule_with_declarations(
                            &format!("r{index}"),
                            index as u32,
                            &[*rule],
                        )
                    })
                    .collect(),
            );
            let sm::Node::Element(root) = &root_component(&expanded.model).root else {
                panic!("stylesheet root must be an element")
            };
            root.style
                .iter()
                .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
                .map(|declaration| declaration.value.clone())
                .expect("fill layers")
        };
        let image = ("background-image", "linear-gradient(red, blue)");
        let sm::StyleValue::FillLayers { layers } = fill(&[
            ("background-repeat", "no-repeat"),
            ("background-position", "center"),
            image,
            ("background-origin", "content-box"),
            ("background-clip", "padding-box"),
            ("background-position-x", "right 4px"),
            ("background-size", "20px"),
        ]) else {
            panic!("composed layers")
        };
        let layer = &layers[0];
        let position = layer.position.as_ref().expect("position");
        assert_eq!((position.x.alignment, position.y.alignment), (1.0, 0.5));
        assert_eq!(position.x.offset.as_ref().map(|o| o.value), Some(-4.0));
        assert_eq!(layer.origin, Some(sm::FillBox::ContentBox));
        assert_eq!(layer.clip, Some(sm::FillBox::PaddingBox));
        assert!(matches!(
            layer.repeat,
            Some(sm::FillRepeat {
                x: sm::FillRepeatMode::NoRepeat,
                y: sm::FillRepeatMode::NoRepeat
            })
        ));
        // A later whole position replaces the axis again.
        let sm::StyleValue::FillLayers { layers } = fill(&[
            image,
            ("background-position-x", "right"),
            ("background-position", "left top"),
        ]) else {
            panic!("composed layers")
        };
        let position = layers[0].position.as_ref().expect("position");
        assert_eq!((position.x.alignment, position.y.alignment), (0.0, 0.0));
        // An unreadable part leaves the whole fill unresolved instead of dropping it.
        assert!(matches!(
            fill(&[image, ("background-repeat", "sometimes")]),
            sm::StyleValue::Unresolved { .. }
        ));
    }

    #[test]
    fn runtime_background_unsupported_values_keep_specific_reasons() {
        let image = "radial-gradient(#cecece 0.8px, transparent 0.8px)";
        let inline_root = expand_inline_style_object(json!({
            "backgroundImage":{"kind":"literal","value":image},
            "backgroundSize":{"kind":"literal","value":"nonsense"}
        }));
        let fill_layers = inline_root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .expect("fill layer declaration");
        let sm::StyleValue::Unresolved { reason, .. } = &fill_layers.value else {
            panic!("unsupported background-size must not resolve fill layers")
        };
        assert_eq!(
            reason,
            "background-size requires unsupported layered-fill evaluation"
        );

        let inline_root = expand_inline_style_object(json!({
            "background":{"kind":"literal","value":"linear-gradient(to middle, #000, #fff)"}
        }));
        let fill_layers = inline_root
            .style
            .iter()
            .find(|declaration| declaration.property == sm::StyleProperty::FillLayers)
            .expect("fill layer declaration");
        let sm::StyleValue::Unresolved { reason, .. } = &fill_layers.value else {
            panic!("unsupported gradient direction must not resolve fill layers")
        };
        assert_eq!(
            reason,
            "background-image requires unsupported layered-fill evaluation"
        );
    }

    #[test]
    fn html_user_agent_origin_covers_blocks_headings_lists_tables_and_hidden() {
        let mut hidden = element("root@hidden", "div", vec![]);
        hidden["props"] = json!({"hidden":{"kind":"literal","value":true}});
        let tree = element(
            "root@0",
            "div",
            vec![
                element("root@h1", "h1", vec![]),
                element("root@p", "p", vec![]),
                element("root@ul", "ul", vec![element("root@li", "li", vec![])]),
                element(
                    "root@table",
                    "table",
                    vec![element(
                        "root@tbody",
                        "tbody",
                        vec![element(
                            "root@tr",
                            "tr",
                            vec![element("root@th", "th", vec![])],
                        )],
                    )],
                ),
                hidden,
                element(
                    "root@strong",
                    "strong",
                    vec![element("root@nested-strong", "strong", vec![])],
                ),
            ],
        );
        let mut source = model(vec![component("root", tree, vec![])]);
        source.extractor.name = "dui-lang-html".into();
        source.built_css_cascade = Some(empty_built_css_cascade());
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let root = &root_component(&expanded.model).root;
        for (tag, display) in [
            ("div", "block"),
            ("h1", "block"),
            ("p", "block"),
            ("ul", "block"),
            ("li", "list-item"),
            ("table", "table"),
            ("tbody", "table-row-group"),
            ("tr", "table-row"),
            ("th", "table-cell"),
        ] {
            let element = find_element(root, tag).expect(tag);
            assert!(
                matches!(style_value(element, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == display),
                "{tag} display"
            );
        }
        let h1 = find_element(root, "h1").expect("h1");
        assert!(
            matches!(style_value(h1, sm::StyleProperty::FontWeight), sm::StyleValue::Number { value } if *value == 700.0)
        );
        assert!(
            matches!(style_value(h1, sm::StyleProperty::FontSize), sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if *value == 2.0)
        );
        let p = find_element(root, "p").expect("p");
        assert!(
            matches!(style_value(p, sm::StyleProperty::MarginTop), sm::StyleValue::Length { value, unit: sm::LengthUnit::Em } if *value == 1.0)
        );
        let ul = find_element(root, "ul").expect("ul");
        assert!(
            matches!(style_value(ul, sm::StyleProperty::PaddingStart), sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 40.0)
        );
        let th = find_element(root, "th").expect("th");
        assert!(
            matches!(style_value(th, sm::StyleProperty::TextAlign), sm::StyleValue::Keyword { value } if value == "center")
        );
        let strong = find_element(root, "strong").expect("strong");
        assert!(
            matches!(style_value(strong, sm::StyleProperty::FontWeight), sm::StyleValue::Number { value } if *value == 700.0)
        );
        let Some(sm::Node::Element(nested_strong)) = strong.children.first() else {
            panic!("nested strong element")
        };
        assert!(
            matches!(style_value(nested_strong, sm::StyleProperty::FontWeight), sm::StyleValue::Number { value } if *value == 900.0)
        );
        let sm::Node::Element(root_element) = root else {
            panic!("root element")
        };
        let Some(sm::Node::Element(hidden_element)) = root_element.children.get(4) else {
            panic!("hidden element must remain the fifth child")
        };
        assert!(
            matches!(style_value(hidden_element, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "none")
        );
    }

    #[test]
    fn html_user_agent_form_controls_reset_inheritance_and_yield_to_author() {
        let mut button = element("root@button", "button", vec![]);
        button["props"] = json!({"type":{"kind":"literal","value":"button"}});
        let tree = element(
            "root@0",
            "div",
            vec![
                button,
                element("root@input", "input", vec![]),
                element(
                    "root@select",
                    "select",
                    vec![element("root@option", "option", vec![])],
                ),
                element("root@textarea", "textarea", vec![]),
            ],
        );
        let mut styled = tree.clone();
        styled["style"] = json!([style_declaration(
            "lineHeight",
            json!({"kind":"length","value":24,"unit":"px"})
        )]);
        let mut source = model(vec![component("root", styled, vec![])]);
        source.extractor.name = "dui-lang-html".into();
        source.built_css_cascade = Some(empty_built_css_cascade());
        let expanded = expand(&source, BTreeMap::new()).expect("expansion");
        let root = &root_component(&expanded.model).root;
        for tag in ["button", "input", "select", "textarea"] {
            let element = find_element(root, tag).expect(tag);
            assert!(
                matches!(style_value(element, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "inline-block"),
                "{tag} display"
            );
            assert!(
                matches!(style_value(element, sm::StyleProperty::LineHeight), sm::StyleValue::Keyword { value } if value == "normal"),
                "{tag} line-height"
            );
            assert!(
                matches!(style_value(element, sm::StyleProperty::FontSize), sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if (*value - 13.3333).abs() < 0.001),
                "{tag} font size"
            );
            assert!(
                matches!(style_value(element, sm::StyleProperty::LetterSpacing), sm::StyleValue::Keyword { value } if value == "normal"),
                "{tag} letter spacing"
            );
            assert!(
                matches!(style_value(element, sm::StyleProperty::TextTransform), sm::StyleValue::Keyword { value } if value == "none"),
                "{tag} text transform"
            );
        }
        assert!(
            matches!(style_value(find_element(root, "button").expect("button"), sm::StyleProperty::FontFamily), sm::StyleValue::Keyword { value } if value == "Arial")
        );
        assert!(
            matches!(style_value(find_element(root, "textarea").expect("textarea"), sm::StyleProperty::FontFamily), sm::StyleValue::Keyword { value } if value == "monospace")
        );
        // Measured Chrome 158: a textarea computes `overflow-wrap: break-word` even under an
        // inherited `anywhere`; button, input and select keep the inherited `normal`.
        assert!(
            matches!(style_value(find_element(root, "textarea").expect("textarea"), sm::StyleProperty::OverflowWrap), sm::StyleValue::Keyword { value } if value == "break-word")
        );
        let option = find_element(root, "option").expect("option");
        assert!(
            matches!(style_value(option, sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "block")
        );
        assert!(
            matches!(style_value(option, sm::StyleProperty::PaddingBottom), sm::StyleValue::Length { value, unit: sm::LengthUnit::Px } if *value == 1.0)
        );

        let mut authored_button = element("root@button", "button", vec![]);
        authored_button["style"] = json!([style_declaration(
            "lineHeight",
            json!({"kind":"number","value":1.2})
        )]);
        let authored_tree = element("root@0", "div", vec![authored_button]);
        let mut authored = model(vec![component("root", authored_tree, vec![])]);
        authored.extractor.name = "dui-lang-html".into();
        authored.built_css_cascade = Some(empty_built_css_cascade());
        let expanded = expand(&authored, BTreeMap::new()).expect("expansion");
        let button = find_element(&root_component(&expanded.model).root, "button").expect("button");
        assert!(
            matches!(style_value(button, sm::StyleProperty::LineHeight), sm::StyleValue::Number { value } if *value == 1.2)
        );

        let mut hidden_input = element("root@hidden-input", "input", vec![]);
        hidden_input["props"] = json!({"type":{"kind":"literal","value":"hidden"}});
        hidden_input["style"] = json!([style_declaration(
            "display",
            json!({"kind":"keyword","value":"block"})
        )]);
        let hidden_tree = element("root@0", "div", vec![hidden_input]);
        let mut hidden_model = model(vec![component("root", hidden_tree, vec![])]);
        hidden_model.extractor.name = "dui-lang-html".into();
        hidden_model.built_css_cascade = Some(empty_built_css_cascade());
        let expanded = expand(&hidden_model, BTreeMap::new()).expect("expansion");
        let input = find_element(&root_component(&expanded.model).root, "input").expect("input");
        let displays: Vec<_> = input
            .style
            .iter()
            .filter(|declaration| declaration.property == sm::StyleProperty::Display)
            .collect();
        assert!(
            displays.len() >= 2,
            "inline display and UA-important display must both stay explicit"
        );
        assert!(
            matches!(displays.last().map(|declaration| &declaration.value), Some(sm::StyleValue::Keyword { value }) if value == "none")
        );

        let bare_tree = element(
            "root@0",
            "div",
            vec![element("root@button", "button", vec![])],
        );
        let mut bare = model(vec![component("root", bare_tree, vec![])]);
        bare.extractor.name = "dui-lang-typescript".into();
        let expanded = expand(&bare, BTreeMap::new()).expect("expansion without author CSS");
        let root = &root_component(&expanded.model).root;
        assert!(
            matches!(style_value(find_element(root, "div").expect("div"), sm::StyleProperty::Display), sm::StyleValue::Keyword { value } if value == "block")
        );
        assert!(
            matches!(style_value(find_element(root, "button").expect("button"), sm::StyleProperty::LineHeight), sm::StyleValue::Keyword { value } if value == "normal")
        );
        assert!(
            expanded
                .model
                .files
                .iter()
                .any(|file| file.path == dui_css::ua::HTML_USER_AGENT_PATH)
        );
    }

    #[test]
    fn environment_state_selects_language_and_resource_availability() {
        let resource = "https://cdn.example/security.js";
        let inputs = json!({
            "defaultState":"default",
            "states":{"default":{
                "environment":{
                    "language":"ko-KR",
                    "resources":{resource:"failed"}
                }
            }}
        });
        let values = input_values(&inputs, Some("default")).expect("inputs");
        assert_eq!(values.environment.language.as_deref(), Some("ko-KR"));
        assert_eq!(
            values.environment.resources.get(resource),
            Some(&ResourceAvailability::Failed)
        );

        let root = component(
            "root",
            element(
                "root@0",
                "div",
                vec![text(
                    "root@1",
                    vec![json!({"kind":"environment","fact":"language"})],
                )],
            ),
            vec![],
        );
        let source = model(vec![root]);
        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "root".into(),
                values: values.clone(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("language expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root element")
        };
        let [sm::Node::Text(text)] = root.children.as_slice() else {
            panic!("language text")
        };
        assert_eq!(
            text.parts,
            vec![sm::Expr::Literal {
                value: json!("ko-KR")
            }]
        );

        let root = component(
            "root",
            json!({
                "kind":"branch",
                "id":"root@0",
                "on":{
                    "kind":"binary",
                    "operator":"===",
                    "left":{"kind":"environment","fact":"resourceAvailability","resource":resource},
                    "right":{"kind":"literal","value":"failed"}
                },
                "arms":[
                    {"when":{"truthy":true},"children":[element("failed","strong",Vec::new())]},
                    {"when":"otherwise","children":[element("loaded","em",Vec::new())]}
                ],
                "location":location(),
            }),
            vec![],
        );
        let source = model(vec![root]);
        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "root".into(),
                values,
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("resource expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!(
                "failed resource must select the strong arm: {:#?}",
                root_component(&expanded.model).root
            )
        };
        assert_eq!(root.tag, "strong");
    }

    #[test]
    fn chromium_font_minimums_come_from_ua_baseline_resources() {
        assert_eq!(
            chromium_font_size_minimums("linux", None),
            Some(sm::FontSizeMinimums {
                hard_px: 0,
                logical_px: 6,
            })
        );
        assert_eq!(
            chromium_font_size_minimums("windows", Some("en-US")),
            Some(sm::FontSizeMinimums {
                hard_px: 0,
                logical_px: 6,
            })
        );
        assert_eq!(
            chromium_font_size_minimums("macos", Some("en-US")),
            Some(sm::FontSizeMinimums {
                hard_px: 0,
                logical_px: 9,
            })
        );
        assert_eq!(
            chromium_font_size_minimums("macos", Some("ko-KR")),
            Some(sm::FontSizeMinimums {
                hard_px: 0,
                logical_px: 10,
            })
        );
        assert_eq!(chromium_font_size_minimums("plan9", Some("en-US")), None);
    }

    #[test]
    fn font_minimum_state_override_is_exact_and_recorded_in_expansion_environment() {
        let inputs = json!({
            "defaultState":"default",
            "states":{"default":{
                "environment":{
                    "fontMinimums":{"hardPx":2,"logicalPx":6}
                }
            }}
        });
        let values = input_values(&inputs, Some("default")).expect("inputs");
        assert_eq!(
            values.environment.font_minimums,
            Some(sm::FontSizeMinimums {
                hard_px: 2,
                logical_px: 6,
            })
        );
        let root = component("root", element("root@0", "div", vec![]), vec![]);
        let source = model(vec![root]);
        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "root".into(),
                values,
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("font minimum expansion");
        assert_eq!(
            expanded.model.environment.and_then(|env| env.font_minimums),
            Some(sm::FontSizeMinimums {
                hard_px: 2,
                logical_px: 6,
            })
        );

        for missing_key in ["hardPx", "logicalPx"] {
            let mut minimums = json!({"hardPx":2,"logicalPx":6});
            minimums
                .as_object_mut()
                .expect("object")
                .remove(missing_key);
            let invalid = json!({
                "defaultState":"default",
                "states":{"default":{
                    "environment":{"fontMinimums":minimums}
                }}
            });
            assert!(
                input_values(&invalid, Some("default")).is_err(),
                "{missing_key} must be required"
            );
        }
    }

    #[test]
    fn absent_or_explicit_unknown_environment_stays_unproven() {
        let inputs = json!({
            "defaultState":"default",
            "states":{"default":{
                "environment":{
                    "language":null,
                    "resources":{"https://cdn.example/security.js":"unknown"}
                }
            }}
        });
        let values = input_values(&inputs, Some("default")).expect("inputs");
        assert_eq!(values.environment.language, None);
        assert_eq!(InputEnvironment::default().language, None);
        assert_eq!(
            InputEnvironment::default().language_source,
            sm::LanguageSource::Unknown
        );
        let root = component(
            "root",
            element(
                "root@0",
                "div",
                vec![text(
                    "root@1",
                    vec![json!({"kind":"environment","fact":"language"})],
                )],
            ),
            vec![],
        );
        let source = model(vec![root]);
        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "root".into(),
                values,
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("unknown expansion");
        let sm::Node::Element(root) = &root_component(&expanded.model).root else {
            panic!("root element")
        };
        assert!(
            root.children
                .iter()
                .any(|node| matches!(node, sm::Node::Placeholder(_))),
            "unknown language must become a placeholder, not an invented value: {root:#?}"
        );
        assert_eq!(
            expanded
                .model
                .environment
                .as_ref()
                .map(|e| e.language.as_deref()),
            Some(None)
        );
        assert_eq!(
            expanded
                .model
                .environment
                .as_ref()
                .map(|e| e.language_source),
            Some(sm::LanguageSource::State)
        );
        assert_eq!(expanded.report.environment.language, None);
        assert_eq!(
            expanded.report.environment.language_source,
            sm::LanguageSource::State
        );
    }

    #[test]
    fn screen_layout_chain_composes_layouts_wrappers_and_validates() {
        let outlet_el = json!({
            "kind": "element",
            "id": "root-layout@outlet",
            "tag": "RouteSlot",
            "role": "routeOutlet",
            "roleProvenance": {
                "origin": "syntax",
                "rule": "neutral-router-outlet",
                "module": "neutral-router",
                "symbol": "RouteSlot"
            },
            "module": "neutral-router",
            "location": location(),
        });
        let root_layout = component(
            "src/layouts/RootLayout.tsx#RootLayout",
            element(
                "root-layout@0",
                "div",
                vec![
                    element(
                        "root-layout@header",
                        "header",
                        vec![text(
                            "root-layout@title",
                            vec![json!({"kind":"literal","value":"App"})],
                        )],
                    ),
                    outlet_el,
                ],
            ),
            vec![],
        );
        let guard = component(
            "src/components/Guard.tsx#Guard",
            json!({
                "kind": "branch",
                "id": "guard@branch",
                "on": {"kind": "slot", "slot": "src/components/Guard.tsx#Guard.signedIn"},
                "arms": [
                    {
                        "when": {"truthy": false},
                        "children": [element("guard@denied", "aside", vec![text("guard@denied-text", vec![json!({"kind":"literal","value":"Denied"})])])]
                    },
                    {
                        "when": "otherwise",
                        "children": [element(
                            "guard@wrap",
                            "article",
                            vec![json!({
                                "kind": "outlet",
                                "id": "guard@children",
                                "slot": "src/components/Guard.tsx#Guard.children",
                                "location": location(),
                            })],
                        )]
                    }
                ],
                "location": location(),
            }),
            vec![
                json!({
                    "id": "src/components/Guard.tsx#Guard.children",
                    "name": "children",
                    "kind": "prop",
                    "type": {"kind": "node"},
                    "origin": "syntax",
                    "location": location(),
                }),
                json!({
                    "id": "src/components/Guard.tsx#Guard.signedIn",
                    "name": "signedIn",
                    "kind": "local",
                    "type": {"kind": "boolean"},
                    "initial": {"kind": "literal", "value": true},
                    "origin": "syntax",
                    "location": location(),
                }),
            ],
        );
        let nested_layout = component(
            "src/layouts/NestedLayout.tsx#NestedLayout",
            element(
                "nested@0",
                "main",
                vec![
                    element(
                        "nested@nav",
                        "nav",
                        vec![text(
                            "nested@nav-text",
                            vec![json!({"kind":"literal","value":"Sub"})],
                        )],
                    ),
                    json!({
                        "kind": "element",
                        "id": "nested@outlet",
                        "tag": "ChildView",
                        "role": "routeOutlet",
                        "roleProvenance": {
                            "origin": "compiler",
                            "rule": "neutral-router-outlet",
                            "module": "neutral-router",
                            "symbol": "ChildView"
                        },
                        "module": "neutral-router",
                        "location": location(),
                    }),
                ],
            ),
            vec![],
        );
        let leaf = component(
            "src/pages/ReportPage.tsx#ReportPage",
            element(
                "leaf@0",
                "section",
                vec![element(
                    "leaf@h1",
                    "h1",
                    vec![text(
                        "leaf@title",
                        vec![json!({"kind":"literal","value":"Analytics"})],
                    )],
                )],
            ),
            vec![],
        );
        let mut source = model(vec![root_layout, guard, nested_layout, leaf]);
        source.screens = serde_json::from_value(json!([{
            "id": "route:/workspace/reports/analytics",
            "name": "ReportPage",
            "route": "/workspace/reports/analytics",
            "component": "src/pages/ReportPage.tsx#ReportPage",
            "layoutChain": [
                "src/layouts/RootLayout.tsx#RootLayout",
                "src/components/Guard.tsx#Guard",
                "src/layouts/NestedLayout.tsx#NestedLayout",
                "src/components/Guard.tsx#Guard"
            ],
            "origin": "syntax",
            "location": location(),
        }]))
        .expect("screen");

        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "src/pages/ReportPage.tsx#ReportPage".into(),
                values: InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("layout chain expansion must succeed and validate");

        assert!(dui_core::source_model::validate(&expanded.model).is_ok());
        assert_eq!(expanded.model.components.len(), 1);
        assert_eq!(expanded.model.screens.len(), 1);
        assert!(expanded.model.screens[0].layout_chain.is_empty());
        assert_eq!(expanded.report.placeholders, 0);

        let root = &expanded.model.components[0].root;
        assert!(
            find_element(root, "header").is_some(),
            "RootLayout header missing"
        );
        assert!(
            find_element(root, "main").is_some(),
            "NestedLayout main missing"
        );
        assert!(
            find_element(root, "nav").is_some(),
            "NestedLayout nav missing"
        );
        assert!(
            find_element(root, "section").is_some(),
            "Leaf section missing"
        );
        assert!(find_element(root, "h1").is_some(), "Leaf heading missing");
        assert!(
            find_element(root, "RouteSlot").is_none() && find_element(root, "ChildView").is_none(),
            "marked routeOutlet elements must be replaced during composition"
        );
    }

    #[test]
    fn screen_layout_chain_missing_outlet_degrades_to_unresolved() {
        let button = component(
            "src/components/ActionButton.tsx#ActionButton",
            json!({
                "kind": "branch",
                "id": "btn@branch",
                "on": {"kind": "slot", "slot": "src/components/ActionButton.tsx#ActionButton.disabled"},
                "arms": [
                    {
                        "when": {"truthy": true},
                        "children": [element("btn@disabled", "span", vec![])]
                    },
                    {
                        "when": "otherwise",
                        "children": [element(
                            "btn@el",
                            "button",
                            vec![json!({
                                "kind": "outlet",
                                "id": "btn@children",
                                "slot": "src/components/ActionButton.tsx#ActionButton.children",
                                "location": location(),
                            })],
                        )]
                    }
                ],
                "location": location(),
            }),
            vec![
                json!({
                    "id": "src/components/ActionButton.tsx#ActionButton.children",
                    "name": "children",
                    "kind": "prop",
                    "type": {"kind": "node"},
                    "origin": "syntax",
                    "location": location(),
                }),
                json!({
                    "id": "src/components/ActionButton.tsx#ActionButton.disabled",
                    "name": "disabled",
                    "kind": "prop",
                    "type": {"kind": "boolean"},
                    "initial": {"kind": "literal", "value": true},
                    "origin": "syntax",
                    "location": location(),
                }),
            ],
        );
        let broken_layout = component(
            "src/layouts/BrokenLayout.tsx#BrokenLayout",
            element(
                "broken@0",
                "div",
                vec![
                    element("broken@header", "header", vec![]),
                    json!({
                        "kind": "instance",
                        "id": "broken@btn",
                        "component": "src/components/ActionButton.tsx#ActionButton",
                        "props": {"disabled": {"kind": "literal", "value": true}},
                        "children": [text("broken@btn-label", vec![json!({"kind":"literal","value":"Save"})])],
                        "location": location(),
                    }),
                ],
            ),
            vec![],
        );
        let leaf = component(
            "src/pages/DetailPage.tsx#DetailPage",
            element("detail@0", "section", vec![]),
            vec![],
        );
        let mut source = model(vec![button, broken_layout, leaf]);
        source.screens = serde_json::from_value(json!([{
            "id": "route:/detail",
            "name": "DetailPage",
            "route": "/detail",
            "component": "src/pages/DetailPage.tsx#DetailPage",
            "layoutChain": ["src/layouts/BrokenLayout.tsx#BrokenLayout"],
            "origin": "syntax",
            "location": location(),
        }]))
        .expect("screen");

        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "src/pages/DetailPage.tsx#DetailPage".into(),
                values: InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("missing outlet must degrade to unresolved and validate");

        assert!(dui_core::source_model::validate(&expanded.model).is_ok());
        assert_eq!(expanded.report.placeholders, 1);
        assert!(
            expanded
                .report
                .placeholders_by_reason
                .keys()
                .any(|reason| reason.contains("missing route outlet")),
            "expected missing route outlet placeholder, got {:?}",
            expanded.report.placeholders_by_reason
        );
        let root = &expanded.model.components[0].root;
        assert!(
            find_element(root, "section").is_none(),
            "leaf must not be guessed into an unrelated position when outlet is missing"
        );
    }

    #[test]
    fn screen_layout_chain_guard_short_circuit_renders_guard_without_missing_outlet() {
        let guard = component(
            "src/components/AuthGuard.tsx#AuthGuard",
            json!({
                "kind": "branch",
                "id": "auth@branch",
                "on": {"kind": "slot", "slot": "src/components/AuthGuard.tsx#AuthGuard.signedIn"},
                "arms": [
                    {
                        "when": {"truthy": false},
                        "children": [element("auth@blocked", "aside", vec![text("auth@txt", vec![json!({"kind":"literal","value":"Restricted"})])])]
                    },
                    {
                        "when": "otherwise",
                        "children": [element(
                            "auth@pass",
                            "div",
                            vec![json!({
                                "kind": "outlet",
                                "id": "auth@children",
                                "slot": "src/components/AuthGuard.tsx#AuthGuard.children",
                                "location": location(),
                            })],
                        )]
                    }
                ],
                "location": location(),
            }),
            vec![
                json!({
                    "id": "src/components/AuthGuard.tsx#AuthGuard.children",
                    "name": "children",
                    "kind": "prop",
                    "type": {"kind": "node"},
                    "origin": "syntax",
                    "location": location(),
                }),
                json!({
                    "id": "src/components/AuthGuard.tsx#AuthGuard.signedIn",
                    "name": "signedIn",
                    "kind": "local",
                    "type": {"kind": "boolean"},
                    "initial": {"kind": "literal", "value": false},
                    "origin": "syntax",
                    "location": location(),
                }),
            ],
        );
        let leaf = component(
            "src/pages/PrivatePage.tsx#PrivatePage",
            element("priv@0", "section", vec![]),
            vec![],
        );
        let mut source = model(vec![guard, leaf]);
        source.screens = serde_json::from_value(json!([{
            "id": "route:/private",
            "name": "PrivatePage",
            "route": "/private",
            "component": "src/pages/PrivatePage.tsx#PrivatePage",
            "layoutChain": ["src/components/AuthGuard.tsx#AuthGuard"],
            "origin": "syntax",
            "location": location(),
        }]))
        .expect("screen");

        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "src/pages/PrivatePage.tsx#PrivatePage".into(),
                values: InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("guard short-circuit must succeed");

        assert!(dui_core::source_model::validate(&expanded.model).is_ok());
        assert_eq!(expanded.report.placeholders, 0);
        let root = &expanded.model.components[0].root;
        assert!(find_element(root, "aside").is_some());
        assert!(find_element(root, "section").is_none());
    }

    #[test]
    fn screen_layout_chain_unmarked_outlet_name_is_not_composed() {
        let layout = component(
            "src/layouts/UnmarkedLayout.tsx#UnmarkedLayout",
            element(
                "unmarked@0",
                "div",
                vec![
                    element("unmarked@header", "header", vec![]),
                    json!({
                        "kind": "element",
                        "id": "unmarked@outlet",
                        "tag": "Outlet",
                        "module": "react-router",
                        "location": location(),
                    }),
                ],
            ),
            vec![],
        );
        let leaf = component(
            "src/pages/LeafPage.tsx#LeafPage",
            element("leaf@0", "section", vec![]),
            vec![],
        );
        let mut source = model(vec![layout, leaf]);
        source.screens = serde_json::from_value(json!([{
            "id": "route:/unmarked",
            "name": "LeafPage",
            "route": "/unmarked",
            "component": "src/pages/LeafPage.tsx#LeafPage",
            "layoutChain": ["src/layouts/UnmarkedLayout.tsx#UnmarkedLayout"],
            "origin": "syntax",
            "location": location(),
        }]))
        .expect("screen");

        let expanded = expand_model(
            &source,
            &ExpandOptions {
                component: "src/pages/LeafPage.tsx#LeafPage".into(),
                values: InputValues::default(),
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .expect("unmarked layout must degrade cleanly and validate");

        assert!(dui_core::source_model::validate(&expanded.model).is_ok());
        assert_eq!(expanded.report.placeholders, 1);
        assert!(
            expanded
                .report
                .placeholders_by_reason
                .keys()
                .any(|reason| reason.contains("missing route outlet")),
            "expected missing route outlet placeholder, got {:?}",
            expanded.report.placeholders_by_reason
        );
        let root = &expanded.model.components[0].root;
        assert!(
            find_element(root, "Outlet").is_some(),
            "unmarked element named Outlet must stay a normal element"
        );
        assert!(
            find_element(root, "section").is_none(),
            "leaf must not be composed into an unmarked element"
        );
    }
    #[test]
    fn static_font_media_unknown_refines_by_viewport_but_handler_stays_unknown() {
        let face = |handler| sm::FontFace {
            id: "sheet.css#font-face-0".into(),
            family: "Evidence".into(),
            style: None,
            weight: None,
            stretch: None,
            display: None,
            unicode_range: None,
            stylesheet: Some("sheet.css".into()),
            stylesheet_sha256: Some("0".repeat(64)),
            screen_evidence: Some(sm::FontFaceScreenEvidence {
                status: sm::FontFaceScreenApplicability::Unknown,
                media: Some("screen and (min-width: 300px)".into()),
                owner_has_event_handler: Some(handler),
                reason: Some("media query requires the target viewport".into()),
            }),
            sources: vec![sm::FontSource::External {
                url: "https://fonts.example.test/evidence.woff2".into(),
                format: Some("woff2".into()),
                asset: None,
                sha256: None,
                bytes: None,
                retrieved_url: None,
                license: None,
            }],
            origin: sm::Origin::Syntax,
            location: sm::Location {
                file: "sheet.css".into(),
                line: 1,
                column: 1,
                start: 0,
                end: 1,
            },
        };
        let viewport = Some(Viewport {
            width: 390.0,
            height: Some(844.0),
            initial_font_size: 16.0,
            color_scheme: None,
            media: MediaEnvironment::default(),
        });
        let mut document = sm::DocumentStyle {
            font_faces: vec![face(false)],
            ..Default::default()
        };
        refine_static_font_screen_evidence(&mut document, viewport);
        assert_eq!(
            document.font_faces[0]
                .screen_evidence
                .as_ref()
                .map(|e| e.status),
            Some(sm::FontFaceScreenApplicability::Applies)
        );

        let mut document = sm::DocumentStyle {
            font_faces: vec![face(true)],
            ..Default::default()
        };
        refine_static_font_screen_evidence(&mut document, viewport);
        assert_eq!(
            document.font_faces[0]
                .screen_evidence
                .as_ref()
                .map(|e| e.status),
            Some(sm::FontFaceScreenApplicability::Unknown)
        );
    }
}
