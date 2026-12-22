//! Versioned source model (schema version 1).
//!
//! The model is what source code declares about its UI: screens, components, data and
//! state slots, the branches and lists that depend on them, item schemas, navigation
//! edges, neutral style properties and design tokens. Language adapters write it from
//! syntax (and optionally an official compiler); the approximate renderer, hot reload,
//! slot toggles and later exports read only this model.
//!
//! The JSON shape is frozen in `schemas/source-model.v1.schema.json` and documented in
//! `docs/en/source-model.md`. Values that are only known at runtime stay explicit
//! placeholders (`opaque` expressions, `unknown` types, `placeholder` nodes, unresolved
//! styles); the model never invents them.

mod drawing;
mod first_letter;
mod font_containers;
mod length_sum;
#[macro_use]
mod simple;
pub mod animation;
mod control;
mod particles;
mod settled;
mod symbol;
mod tab_stops;
mod validate;

pub use control::{Control, ControlState};
pub use length_sum::{LengthSum, LengthTerms};
pub use particles::{Particle, ParticleCell, ParticleOrigin, Particles};
pub use settled::{role_tag, settled};
pub use simple::{
    PLACEMENT_AREA, PLACEMENT_TACTICS, SIMPLE_STYLES, SNAP_ALIGNMENTS, ShapeKind, SimpleInitial,
    SimpleStyle, SimpleValue, WILL_CHANGE, element_reference_id, layout_pending,
    layout_pending_style,
};
pub use symbol::{Symbol, SymbolDrawing, SymbolGlyph, SymbolPath, SymbolSet};

/// Returns whether a typed style value is representable for a model property.
/// Expansion uses this before replacing an unresolved cascade declaration.
pub fn accepts_style_value(property: StyleProperty, value: &StyleValue) -> bool {
    validate::accepts(property, value)
}

#[cfg(test)]
mod tests;

pub use drawing::{
    DrawBlend, DrawCommand, DrawFillRule, DrawFilter, DrawFont, DrawImageSource, DrawLineCap,
    DrawLineJoin, DrawPaint, DrawPaintSource, DrawPath, DrawSegment, DrawShadow, DrawSpread,
    DrawStop, DrawStroke, DrawTextAlign, DrawTextBaseline, Drawing, DrawingSource,
};
pub use font_containers::{
    FONT_EXTENSIONS, font_extension, font_format_supported, font_magic_matches,
    font_tech_supported, font_type_of,
};
pub use tab_stops::{MAX_TAB_STOPS, TabAlignment, TabStopSpec, parse_tab_stops};
pub use validate::{ModelError, validate, validate_and_find_node};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The only schema version this module reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceModel {
    pub schema_version: u32,
    pub extractor: Extractor,
    pub files: Vec<SourceFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<Screen>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
    /// Effective document typography extracted from a bundled stylesheet, when proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_style: Option<DocumentStyle>,
    /// Occurrence-specific proof that two intrinsic source elements are direct parent and
    /// child in one emitted initial document. Expansion may use this only for the exact
    /// route, build and pre-script state the evidence names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub document_ancestry: Vec<DocumentAncestryProof>,
    /// Shared built-CSS cascade evidence used by expansion-time per-instance proofs.
    /// Rules are stored once here and declarations reference them by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_css_cascade: Option<BuiltCssCascade>,
    /// Declared motion timelines and bindings. Playback inputs such as clocks and gesture
    /// velocity remain outside the source model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motion: Vec<Motion>,
    /// Everything that changes over time, in the union form. The sampler of `crate::motion`
    /// reads it together with `motion`; renderers read neither.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animations: Vec<animation::Animation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_schemas: Vec<ItemSchema>,
    /// Standard storage/cookie reads proven by syntax or the official compiler.
    /// A missing key means the key is dynamic or otherwise unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub session_reads: Vec<SessionRead>,
    /// Standard storage writes whose serialized value shape is proven by the official compiler.
    /// Only literal-key `Storage.setItem` writes through the platform JSON serializer appear here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub session_writes: Vec<SessionWrite>,
    /// Standard `fetch` request sites whose response type is proven by the official compiler.
    /// A missing URL means the request target is dynamic or otherwise unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fetch_reads: Vec<FetchRead>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<Token>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Edge>,
    /// Routes the router configuration declares as redirects. A redirect route is not a
    /// screen: a request for `from` is answered by the declared target. Additive schema-v1
    /// feature (`ReaderFeature::RedirectEdge`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redirect_edges: Vec<RedirectEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
    /// Input values selected from type-derived mocks by expansion. Source extraction never
    /// writes this field; it exists only in expanded artifacts so renderers can label them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mock_values: Vec<MockValue>,
    /// Host viewport values selected by expansion. Source extraction never writes this field;
    /// it exists only in expanded artifacts so renderers can label viewport-proven values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewport_values: Vec<MockValue>,
    /// Expansion environment facts resolved by the CLI shell and passed through the pure core.
    /// Source extraction leaves this absent; expansion writes it even when the language is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<ExpansionEnvironment>,
    /// The document the browserless executor ran for an executed expansion. Source
    /// extraction never writes this field; renderers use it to load the executed tree's
    /// same-origin resources from the build output the executor served.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executed_document: Option<ExecutedDocument>,
}

/// Where an executed document's same-origin resources live. `url` is the settled URL of
/// the executed document. `servedRoot` is the `file:` URL of the client build output that
/// the executor served at the root path (`/`) of `url`'s origin. A same-origin resource URL
/// maps to `servedRoot` joined with its path; every other URL stays as written, and a
/// mapped resource that cannot be read stays visibly unresolved in the renderer.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutedDocument {
    pub url: String,
    pub served_root: String,
    /// Remote stylesheets and font files the executed document loads, as dui read them.
    /// A renderer answers these URLs from the recorded copies, never from the network;
    /// any other remote stylesheet or font stays unloaded and visibly unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote_resources: Vec<RemoteResource>,
    /// Selected execution time and the bounded virtual-time states observed by the executor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<ExecutionTimeEvidence>,
    /// Deterministic environment inputs and observed clock/randomness usage for this execution.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub determinism: Option<ExecutionDeterminismEvidence>,
}

/// Deterministic sandbox inputs and observed clock/randomness reads recorded by the executor.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionDeterminismEvidence {
    pub schema_version: u32,
    pub fixed_now: i64,
    pub seed: u32,
    pub locale: String,
    pub timezone: String,
    #[serde(default)]
    pub clock_reads: u64,
    #[serde(default)]
    pub random_reads: u64,
}

/// One selectable virtual-time execution state. `timeMs` is virtual time since document
/// execution began; `afterSettleMs` is the same state relative to settle.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionTimeState {
    pub id: String,
    pub kind: String,
    pub time_ms: u64,
    pub after_settle_ms: u64,
    /// Quiet window in milliseconds ending at this state's capture. Effects can only
    /// start or change when an input the style system reads changes: a document mutation,
    /// observed form-control IDL state or a CSSOM write. Every animation visible in the
    /// capture is at least this old. Absent when the window is not proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet_ms: Option<u64>,
    pub provenance: String,
}

/// Execution-time evidence for an executed expansion. States outside the fixed count or
/// virtual horizon are unknown rather than guessed.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionTimeEvidence {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<ExecutionTimeState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offered: Vec<ExecutionTimeState>,
    pub max_states: u64,
    pub horizon_ms: u64,
    pub capped: bool,
    pub beyond_horizon: bool,
}

/// What a remote resource is to the document that loads it.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemoteResourceKind {
    Stylesheet,
    Font,
    Fetch,
    XmlHttpRequest,
    Img,
    SvgImage,
    SvgUse,
    Icon,
}

/// One remote response with its provenance. `sha256` addresses the exact bytes dui read;
/// `asset` names the content-addressed copy published beside the model
/// (`remote-<sha256>`). `fetchedAt` is the time of the network fetch that produced the
/// cached copy, so replaying the cache reproduces the same record. `requestOrigin` is the
/// origin the request carried in its `Origin` header: present exactly for CORS-mode
/// fetches (font files, after the CSS Fonts font fetching requirements), absent for
/// `no-cors` fetches (stylesheets, images), because servers may vary their response on it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RemoteResource {
    pub url: String,
    pub final_url: String,
    pub kind: RemoteResourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_control_allow_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_origin: Option<String>,
    pub sha256: String,
    pub bytes: u64,
    pub fetched_at: String,
    pub asset: String,
}

/// One JSON input value whose provenance is a type-derived mock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MockValue {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    pub value: Value,
    pub provenance: String,
}

/// Where the expansion language came from. The CLI shell is the only component allowed to
/// read the OS preference; the pure core receives the result as input.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LanguageSource {
    Cli,
    State,
    Os,
    #[default]
    Unknown,
}

/// Reference-engine font-size minimums, in CSS pixels. Chromium stores these
/// settings as integer preferences; zero disables the corresponding minimum.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontSizeMinimums {
    pub hard_px: u32,
    pub logical_px: u32,
}

/// The kind of scroll indicator the expansion environment uses. Classic scroll
/// indicators consume layout space in a gutter; overlay scroll indicators paint over
/// the content and reserve no layout space (CSS Overflow 3 §5.2).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScrollbarType {
    Classic,
    Overlay,
}

/// Scroll-indicator facts of one expansion environment. `type` alone does not prove a
/// thickness: each classic thickness is recorded separately because `auto` and `thin`
/// are UA-defined values. Overlay scrollbars reserve no space regardless of thickness.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScrollbarEnvironment {
    #[serde(rename = "type")]
    pub kind: ScrollbarType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_thickness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thin_thickness: Option<f64>,
}

/// The safe-area insets of the screen in CSS pixels: how far system bars, display cutouts
/// and rounded corners reach in from each physical edge of the viewport (CSS Environment
/// Variables 1 `safe-area-inset-*`, UIKit `safeAreaInsets`, Android `WindowInsets`). A
/// rectangular screen without bars has zero insets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SafeAreaInsets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// Environment facts recorded in an expanded artifact.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExpansionEnvironment {
    /// The resolved BCP 47 language tag, or JSON null when no usable language exists.
    pub language: Option<String>,
    pub language_source: LanguageSource,
    /// Effective reference-engine font-size minimums used by expansion, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_minimums: Option<FontSizeMinimums>,
    /// Scroll-indicator type and classic thicknesses, when the environment proves them.
    /// Absent means the type itself is unknown; a missing classic thickness means that
    /// width value's thickness is unknown even when the type is classic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scrollbar: Option<ScrollbarEnvironment>,
    /// The safe-area insets of the screen. Absent means none are known, which readers
    /// take as zero, the insets of a rectangular screen without bars.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_area: Option<SafeAreaInsets>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Extractor {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceFile {
    /// Project-relative path with `/` separators.
    pub path: String,
    pub language: Language,
    /// Lowercase hex SHA-256 of the file bytes the model was built from.
    pub sha256: String,
    /// Project files this file imports, sorted. Packages are not listed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    Typescript,
    Vue,
    Svelte,
    Swift,
    Kotlin,
    Dart,
    Css,
    Html,
    Json,
}

/// Where a fact came from. `inferred` marks a gap filled by AI or a heuristic.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Syntax,
    Compiler,
    Inferred,
}

/// A source range. `line` and `column` are 1-based (column counts Unicode scalar values);
/// `start` and `end` are 0-based UTF-8 byte offsets, `end` exclusive.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Location {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Screen {
    pub id: String,
    pub name: String,
    /// Route path when a router declares the screen; absent for root views.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    /// Source-declared path pattern. Parameter values and a concrete destination are unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_template: Option<String>,
    pub component: String,
    /// Enclosing layout, guard and wrapper components proven by route composition,
    /// outermost first. This is evidence about the screen's source composition, not a
    /// synthesized component or a rendering instruction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout_chain: Vec<String>,
    pub origin: Origin,
    pub location: Location,
}

/// The identity mechanism behind document-ancestry evidence. Version 1 accepts only an
/// explicit element mapping emitted with the build; matching ids, text or subtree shape are
/// not identity evidence.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentAncestryIdentity {
    BuildElementMapping,
}

/// One proof-critical build input bound into document-ancestry evidence.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryBuildInput {
    /// Project-relative path with `/` separators.
    pub path: String,
    /// Lowercase hex SHA-256 of the exact bytes the build used or emitted.
    pub sha256: String,
}

/// Build inputs and outputs bound into one document-ancestry proof.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryBuild {
    /// Lowercase hex SHA-256 of the exact build identifier bytes. The shell that stages the
    /// evidence verifies them before the proof enters the model.
    pub id_sha256: String,
    /// Lowercase hex SHA-256 of the archived element-mapping artifact bytes.
    pub mapping_sha256: String,
    /// Proof-critical build inputs, sorted by path. A shell may require this set to be the
    /// complete extraction input set when the proof is first staged.
    pub inputs: Vec<DocumentAncestryBuildInput>,
}

/// One endpoint of a proven document edge. `element` is the source element id resolved
/// from build element mapping; `document` is the element's occurrence-specific XPath in
/// the emitted initial document.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryEndpoint {
    pub element: String,
    pub document: String,
}

/// Occurrence-specific proof that `parent` is the direct document parent of `child` in a
/// particular emitted initial document. The evidence is scoped to one application root,
/// concrete route, build, output digest and pre-script input state. It never licenses the
/// same projection after hydration or in another state.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentAncestryProof {
    pub identity: DocumentAncestryIdentity,
    /// Project-relative application root, or `.` for the project root.
    pub app: String,
    /// Concrete route whose emitted document carries the proof.
    pub route: String,
    /// Selected pre-script source-input state. The proof is not reusable for any other state.
    pub initial_state: String,
    /// Project-relative emitted HTML output the mapping describes.
    pub output: String,
    /// Lowercase hex SHA-256 of the emitted HTML bytes.
    pub document_sha256: String,
    pub build: DocumentAncestryBuild,
    pub parent: DocumentAncestryEndpoint,
    pub child: DocumentAncestryEndpoint,
    /// Static element instance path from the component root through the child endpoint.
    /// Version 1 is intentionally narrow: every step must be a statically present element
    /// in one component definition, and expansion must still find exactly one occurrence.
    pub source_instance_path: Vec<String>,
    /// Complete document element path for the proven edge, outermost first. For a direct
    /// edge this is exactly the parent endpoint followed by the child endpoint.
    pub document_path: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Component {
    pub id: String,
    pub name: String,
    pub location: Location,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub slots: Vec<Slot>,
    pub root: Node,
}

/// The runtime measurement family recorded for a slot. Element measurements are values
/// observed from laid-out elements rather than from the logical viewport.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MeasurementKind {
    Element,
}

/// Additive evidence that a slot is read from, or deterministically derived from, a runtime
/// measurement. `depends_on` names the measured slots read by the derivation. `first_render`
/// is present only when bounded source projection proves the first client render value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Measurement {
    pub kind: MeasurementKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_render: Option<Expr>,
}

/// Browser storage area or cookie read mechanism proven at a call/property site.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionReadMechanism {
    LocalStorage,
    SessionStorage,
    CookieStore,
    DocumentCookie,
}

/// One standard storage or cookie read. The key is present only when syntax or the official
/// checker proves a string literal; dynamic reads stay explicit instead of being guessed.
/// `consumer_type` is the checked type into which the read value is consumed when known.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionRead {
    pub id: String,
    pub mechanism: SessionReadMechanism,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(rename = "consumerType")]
    pub consumer_type: TypeRef,
    /// Official-checker structural shape of the consumed value, before translation into item schemas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumer_shape: Option<Value>,
    /// Source-proven site and mechanism that established `consumer_shape` when it is not
    /// merely the storage API's string type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumer_shape_proof: Option<SessionShapeProof>,
    pub origin: Origin,
    pub location: Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresolved: Option<String>,
}

/// How a structured storage consumer shape was proven.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionShapeProofKind {
    TypeGuard,
    AnnotatedBinding,
    Assertion,
    ReturnType,
    LiteralComparison,
}

/// The source site that proves a structured storage consumer shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionShapeProof {
    pub kind: SessionShapeProofKind,
    pub location: Location,
}

/// One compiler-proven structured write to browser storage. The key and value shape are
/// required because dynamic or unrepresentable writes cannot seed a deterministic value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionWrite {
    pub id: String,
    pub mechanism: SessionReadMechanism,
    pub key: String,
    /// Official-checker structural shape of the value passed to the platform JSON serializer.
    pub value_shape: Value,
    pub origin: Origin,
    pub location: Location,
}

/// One standard `fetch` call proven at source. `response_shape` is the official-checker
/// structural type of the JSON body only when the consuming expression gives that type
/// directly; otherwise the read stays unresolved and execution must not invent a response.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FetchRead {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_shape: Option<Value>,
    pub origin: Origin,
    pub location: Location,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresolved: Option<String>,
}

/// A value the component reads that a reviewer may set: a prop, declared local state,
/// or data from a store, context, route, query or other external call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Slot {
    pub id: String,
    pub name: String,
    pub kind: SlotKind,
    #[serde(rename = "type")]
    pub ty: TypeRef,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Initial value of local state, or the default of a prop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial: Option<Expr>,
    /// Source-proven first-client-render value of an external-store snapshot. This is not
    /// a universal initial: expansion input generation may place it only in the first-visit layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_visit: Option<Expr>,
    /// Runtime-measurement evidence for element-measured reads and finite derivations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measurement: Option<Measurement>,
    /// Source text of the read for store, context, route, query and external slots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub origin: Origin,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlotKind {
    Prop,
    Local,
    Store,
    Context,
    Route,
    Query,
    External,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum TypeRef {
    Boolean,
    String,
    Number,
    /// A closed set of literal values.
    Enum {
        values: Vec<Value>,
    },
    Array {
        item: Box<TypeRef>,
    },
    /// An object described by an item schema.
    Object {
        schema: String,
    },
    /// UI content passed in (children, `ReactNode`, `@ViewBuilder`).
    Node,
    Function,
    Unknown {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
    },
}

/// A documented registry class-helper rule applied because the package is installed in the
/// selected project. `rule` and `package` carry versioned provenance, for example
/// `clsx-2` and `clsx@2.1.1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryClass {
    pub rule: String,
    pub package: String,
    pub helper: RegistryClassHelper,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<RegistryClassConfig>,
}

/// Documented registry class helpers with versioned clean-room semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegistryClassHelper {
    Clsx,
    Cva,
    #[serde(rename = "tailwindMerge")]
    TailwindMerge,
    Cn,
}

/// Static helper configuration extracted from project source. Values are limited to
/// documented string shapes; unsupported dynamic configuration leaves the call opaque.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum RegistryClassConfig {
    #[serde(rename_all = "camelCase")]
    Cva {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        variants: BTreeMap<String, BTreeMap<String, String>>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        default_variants: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        compound_variants: Vec<RegistryCvaCompoundVariant>,
    },
    #[serde(rename_all = "camelCase")]
    TailwindMerge {
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        theme: BTreeMap<String, Vec<String>>,
    },
}

/// A documented cva compound variant. Every variant value is a finite set because cva
/// accepts one value or an array of values for each compound condition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryCvaCompoundVariant {
    pub variants: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentFact {
    Language,
    Languages,
    ResourceAvailability,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Expr {
    Environment {
        fact: EnvironmentFact,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resource: Option<String>,
    },
    /// A value supplied by the nearest enclosing provider, across component outlets.
    Context {
        context: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
        /// The `createContext` fallback used when no provider encloses the read.
        /// Absent means the fallback is outside the bounded proof subset.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<Box<Expr>>,
    },
    /// Own fields of a record. Unresolved properties remain unknown independently.
    Record {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<Box<Expr>>,
        fields: BTreeMap<String, Expr>,
    },
    Literal {
        value: Value,
    },
    /// JSON data shipped as a project file. The expression carries provenance only;
    /// expansion receives the bounded bytes through source inputs, keyed by `sha256`.
    #[serde(rename_all = "camelCase")]
    StaticAsset {
        path: String,
        sha256: String,
    },
    /// A source-proven width query evaluated against the logical screen viewport.
    #[serde(rename_all = "camelCase")]
    ViewportMatches {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_width: Option<Length>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_width: Option<Length>,
    },
    /// A literal media query evaluated by expansion against the logical viewport and
    /// proven document colour scheme. Unsupported features remain unresolved.
    ViewportMedia {
        query: String,
    },
    /// The logical viewport width in CSS pixels, known only to expansion.
    ViewportWidth,
    /// The logical viewport height in CSS pixels, known only to expansion.
    ViewportHeight,
    /// A read of a slot of the enclosing component, optionally a field path into it.
    Slot {
        slot: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
    },
    /// A read of the current item of an enclosing list node: a field-to-UI binding.
    Item {
        list: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
    },
    /// A read of a render-function parameter bound by an enclosing `invoke` node.
    Binding {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
    },
    /// An ordered collection whose elements can carry lexical render templates.
    Array {
        items: Vec<Expr>,
    },
    /// Project the elements of a bounded input array using a lexical parameter.
    Project {
        source: Box<Expr>,
        parameter: String,
        body: Box<Expr>,
    },
    /// Select the first or all rows with a known scalar field strictly equal to the comparison value.
    SelectRows {
        source: Box<Expr>,
        field: String,
        equals: Box<Expr>,
        first: bool,
    },
    /// Iterate a source-constructed map in insertion order, retaining the last value for duplicate keys.
    MapPairs {
        source: Box<Expr>,
    },
    /// Build a string-keyed lookup from an array of [key, value] pairs.
    Entries {
        source: Box<Expr>,
    },
    /// A JSX callback value. Captures its declaration scope when the expression is read.
    /// Drawn only through an `invoke` node. A zero-argument function is still a callback.
    Template {
        node: Box<Node>,
    },
    /// A UI node value, drawn where the expression is read.
    /// Distinct from `Template`: the node is the element or fragment itself, not a render function.
    NodeValue {
        node: Box<Node>,
    },
    /// A bounded object literal with statically visible keys.
    Object {
        properties: BTreeMap<String, Expr>,
    },
    /// A bounded keyed lookup. Both object and key are model expressions; a missing key or
    /// unknown input stays unresolved rather than falling back to another entry.
    Index {
        object: Box<Expr>,
        key: Box<Expr>,
    },
    /// Read from a nullable receiver. Known nullish receivers short-circuit without reading the key.
    OptionalIndex {
        object: Box<Expr>,
        key: Box<Expr>,
    },
    /// Select a value using only the active arm, as in a JSX prop expression.
    Conditional {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternate: Box<Expr>,
    },
    /// A deterministic unary operation over a modeled value.
    Unary {
        operator: String,
        value: Box<Expr>,
    },
    /// A deterministic binary operation over modeled values.
    Binary {
        operator: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A versioned registry class-helper invocation recorded only when the installed
    /// package version is inside the documented rule range.
    #[serde(rename_all = "camelCase")]
    RegistryClass {
        registry_class: Box<RegistryClass>,
    },
    /// A pure project function or closure. The body is already lowered to model expressions;
    /// expansion binds positional arguments in the captured lexical scope and never executes source code.
    Function {
        parameters: Vec<BindingPattern>,
        body: Box<Expr>,
    },
    /// A bounded call of a pure project function value with positional arguments.
    Call {
        callee: Box<Expr>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        arguments: Vec<Expr>,
    },
    /// A bounded function body with lexical locals, loops and mutation confined to values
    /// created inside that evaluation. Evaluation is deterministic and step-bounded.
    Program {
        statements: Vec<ProgramStatement>,
    },
    /// A documented pure built-in operation. `name` is a closed adapter-written operation id,
    /// never arbitrary source text.
    Builtin {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        arguments: Vec<Expr>,
    },
    /// The source keyword `undefined`. This is a known undefined value.
    /// An opaque expression whose text is the same word stays unresolved.
    Undefined,
    /// Code the model does not evaluate. `reads` lists the slot and item reads in it.
    Opaque {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        reads: Vec<Expr>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Node {
    Fragment(Fragment),
    Element(Element),
    /// A one-child ordered wrapper. Nesting layers reproduces modifier order exactly.
    Layer(Layer),
    Instance(Instance),
    Text(Text),
    Branch(Branch),
    List(List),
    Outlet(Outlet),
    /// A function passed as renderable UI input. The node is a value template; it is
    /// drawn only through an `invoke` node, never executed as code.
    RenderFunction(RenderFunction),
    /// A bounded render-prop invocation: one callee expression and positional arguments.
    Invoke(Invoke),
    /// A bounded `React.createElement` call with statically visible props and children.
    CreateElement(CreateElement),
    Placeholder(Placeholder),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProvidedValue {
    pub context: String,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fragment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provides: Option<ProvidedValue>,
    pub id: String,
    pub children: Vec<Node>,
    pub location: Location,
}

/// Expansion-time tri-state evidence for one class token. `maybe` means the token is
/// present in some but not every finite interpretation of the source expression.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ElementClassPresence {
    Present,
    Maybe,
}

/// The component instance and prop that supplied a class token while expansion inlined
/// the caller chain. The location is the instance's source location.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CallerClassSource {
    pub instance: String,
    pub prop: String,
    pub location: Location,
}

/// One class token in expansion-time element class evidence.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementClassFact {
    pub name: String,
    pub presence: ElementClassPresence,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<CallerClassSource>,
}

/// Tri-state evidence for an element's class set. Static extraction uses it when client
/// scripts make the parsed class attribute only pre-script evidence; expansion also uses it
/// for open runtime class expressions. When `closed` is false an opaque runtime string can
/// add classes outside this list, so absence of a token is not a proof. When it is true,
/// tokens not listed are absent; `maybe` tokens are the only uncertain ones.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementClassEvidence {
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<ElementClassFact>,
}

/// A literal CSS string at an originating element. The string is paint and
/// layout evidence, never a DOM child, a text edit target or a translated label.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratedString {
    pub text: String,
    pub location: Location,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratedText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<GeneratedString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<GeneratedString>,
}

/// Boxes an element generates around its own content without a DOM node behind them
/// (CSS Pseudo-Elements 4 §4.1). Each side is an ordinary element node carrying its own
/// resolved style and generated content, so every reader treats it like any other box.
/// They stay outside `children`: they change no sibling path, `:empty` match, source
/// text or edit target. [`Node::attach_generated_boxes`] yields the tree a renderer draws.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratedBoxes {
    /// Box before the element's first child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Node>,
    /// Box after the element's last child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Node>,
    /// `::first-letter` (CSS Pseudo-Elements 4 §2.3): an element with the box's own style
    /// and no children. [`Node::attach_generated_boxes`] wraps the first letter of the
    /// element's first formatted line in it, or drops it when there is no letter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_letter: Option<Node>,
    /// `::first-line` (CSS Pseudo-Elements 4 §2.2): an element with the style of the
    /// element's first formatted line and no children. Readers apply it to that line;
    /// attached, it is the element's last child and generates no box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_line: Option<Node>,
}

/// Tag of the element node in [`GeneratedBoxes::before`]. No source element can use it.
pub const GENERATED_BEFORE_TAG: &str = "dui:before";
/// Tag of the element node in [`GeneratedBoxes::after`].
pub const GENERATED_AFTER_TAG: &str = "dui:after";
/// Tag of the element node in [`GeneratedBoxes::first_letter`].
pub const GENERATED_FIRST_LETTER_TAG: &str = "dui:first-letter";
/// Tag of the element node in [`GeneratedBoxes::first_line`].
pub const GENERATED_FIRST_LINE_TAG: &str = "dui:first-line";

/// Where a list item's marker box participates in inline layout (CSS Lists 3 §3.5).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ListMarkerPosition {
    Inside,
    Outside,
    Unresolved { reason: String },
}

/// The contents of a list item's marker box (CSS Lists 3 §3.2). The text is the
/// counter-style representation including its prefix and suffix. An image reuses the
/// model's image style value, including whatever intrinsic-resource evidence expansion
/// proved; missing dimensions are absent, never zeroes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ListMarkerContent {
    None,
    Text {
        text: String,
        /// Predefined Counter Styles 3 style that generated this text. Absent for
        /// literal `content` strings, even when their text happens to be the same.
        /// Symbolic counter identity is layout evidence because the UA may render those
        /// styles with a UA-chosen image or font rather than the element's font.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        counter_style: Option<String>,
    },
    Image {
        image: Box<StyleValue>,
        /// The image is the `::marker` box's `content` rather than `list-style-image`.
        /// A content image is laid out like marker text; a `list-style-image` marker
        /// keeps the user agent's gap before the list item's content. Absent means false.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        from_content: bool,
    },
    Unresolved {
        reason: String,
    },
}

/// The text style of a list marker. Values are the marker pseudo-element's computed
/// values after the user-agent `::marker` rules and applicable author `::marker` rules;
/// they are not raw declarations for a renderer to cascade again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ListMarkerFont {
    Resolved(Box<ListMarkerFontResolved>),
    Unresolved { reason: String },
}

/// The resolved computed font values of a list marker pseudo-element. Boxing the
/// values in `ListMarkerFont::Resolved` keeps the marker enum compact while the wire
/// representation remains the same flat object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListMarkerFontResolved {
    pub family: StyleValue,
    pub size: StyleValue,
    pub weight: StyleValue,
    pub style: StyleValue,
    pub letter_spacing: StyleValue,
    pub line_height: StyleValue,
    pub white_space: StyleValue,
    pub text_transform: StyleValue,
    pub variant_numeric: StyleValue,
}

/// A list item's generated marker box. This is element-level generated content, never
/// a DOM child: inserting it into `children` would change sibling paths, `:empty`, and
/// the source text inventory. All three facets are explicit so a renderer never falls
/// back to raw list-style CSS. Old models simply lack this optional field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListMarker {
    pub position: ListMarkerPosition,
    pub content: ListMarkerContent,
    pub font: ListMarkerFont,
    /// The marker text color when expansion proved it; absent means the marker uses the
    /// originating element's color. An unresolved color never becomes a guessed paint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<StyleValue>,
    pub location: Location,
}

/// Identity of an external component boundary omitted from a proven box-free document
/// projection. The element is evidence about the source boundary, not a layout child.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OmittedComponentAncestor {
    pub id: String,
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    pub location: Location,
}

/// A platform element or a component the model does not describe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Element {
    /// Records applied in source order before the trailing named props and children.
    /// Spread records use the same merge semantics as component-instance `propSources`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prop_sources: Vec<Expr>,
    pub id: String,
    pub tag: String,
    /// Platform-neutral element kind. `tag` remains the source spelling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ElementRole>,
    /// Provenance for `role` when assigned from compiler or syntax import facts and a rule pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_provenance: Option<Box<ElementRoleProvenance>>,
    /// Package that exports the tag, for components from libraries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// Installed `package@version` evidence that supplied static data for an intrinsic element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Expr>,
    /// Expansion-only tri-state class evidence and caller-class provenance. Source
    /// extraction leaves this absent; `dui expand` writes it only when it adds evidence
    /// beyond the literal class attribute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_evidence: Option<ElementClassEvidence>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleDeclaration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved_style: Vec<UnresolvedStyle>,
    /// Winning CSS declarations for properties outside the neutral StyleProperty vocabulary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmodeled_style: Vec<UnmodeledStyle>,
    /// Expansion-only literal text from compiled ::before and ::after rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_text: Option<Box<GeneratedText>>,
    /// Expansion-only boxes generated before and after the element's own content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_boxes: Option<Box<GeneratedBoxes>>,
    /// Expansion-only marker box evidence for a list item (CSS Lists 3). Absent in
    /// models written before marker modeling and on elements that are not list items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<Box<ListMarker>>,
    /// External component boundaries between this element and its proven document parent
    /// that expansion omitted because occurrence-specific document-ancestry evidence proved
    /// they produce no element in that initial document. Source extraction never writes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted_component_ancestors: Vec<OmittedComponentAncestor>,
    /// What the app draws on the element itself with drawing commands, such as a canvas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<Box<Drawing>>,
    /// The platform control this element stands for. `crate::controls` draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<Box<Control>>,
    /// The picture from an icon set this element stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<Box<Symbol>>,
    /// Particles over the background of this element and under its content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particles: Option<Box<Particles>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    /// Shadow-root evidence attached to this element at the documented observation time.
    /// `children` remains the host's light-tree child list. It is not the flattened tree:
    /// a reader that supports this additive feature must use the root's slot assignment
    /// and scoped-tree evidence instead of treating light children as rendered content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_root: Option<Box<ShadowRoot>>,
    pub location: Location,
}

/// Whether a shadow root exposes its tree to outside DOM access. A closed root is still
/// rendering evidence; its omitted content is unknown, never empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowRootMode {
    Open,
    Closed,
}

/// The shadow root's slot assignment mode at the observation time (WHATWG DOM).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowSlotAssignment {
    Named,
    Manual,
}

/// How much of the shadow tree this evidence represents. The two projection variants are
/// exact visual facts proved at extraction time; `represented` is complete structure whose
/// scoped rendering may still be unsupported by a reader, and `omitted` is explicitly
/// unknown rather than empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowRootProjection {
    Represented,
    DefaultSlot,
    EmptyLiveRegion,
    Omitted,
}

/// Why shadow-tree content is omitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowRootOmission {
    Closed,
    Truncated,
    Unsupported,
}

/// Versioned shadow-root evidence attached to a host element.
///
/// `children` is the shadow root's own child list when fully represented. It is not part
/// of the host element's light-tree `children`. `slots` records direct assignment in
/// shadow-tree order; fallback content remains the slot element's ordinary children.
/// `styleSheets` is ordered as the root's final CSS style sheets: tree-order style/link
/// sheets first, then adopted sheets in array order (CSSOM 1 §6.2). No sheet in this list
/// applies outside its root without implementing the shadow cascade contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowRoot {
    pub version: u32,
    pub mode: ShadowRootMode,
    pub slot_assignment: ShadowSlotAssignment,
    pub projection: ShadowRootProjection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_cause: Option<ShadowRootOmission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<Node>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<ShadowSlot>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_sheets: Option<Vec<ShadowStyleSheet>>,
}

/// Direct slottable assignment for one slot at the observation time. Nested slot
/// redistribution is derived by consumers through the nested root's own slot records.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowSlot {
    /// Node identifier of the `slot` element in this root's represented tree.
    pub slot: String,
    /// The slot's normalized name. The empty string is the default slot.
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assigned: Vec<ShadowAssignedNode>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowAssignedNodeKind {
    Element,
    Text,
}

/// One assigned slottable. `node` is the identifier of the direct light child when that
/// child has visible model content. An empty text slottable has no box but still suppresses
/// fallback content, so it is recorded as kind `text` without a node reference.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowAssignedNode {
    pub kind: ShadowAssignedNodeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowStyleSheetKind {
    Style,
    Link,
    Adopted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShadowStyleSheetStatus {
    Readable,
    Failed,
    Unreadable,
}

/// One CSS style sheet in a shadow root's final style-sheet order. `cssText` is the CSSOM
/// serialization at the observation time, bounded by the producing extractor; it is
/// evidence, not executable input. `owner` identifies the style or link element in this
/// root's represented tree. Constructed/adopted sheets have no owner element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowStyleSheet {
    pub kind: ShadowStyleSheetKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
    pub status: ShadowStyleSheetStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Element {
    /// The conservative visual child view available to consumers that do not implement
    /// the WHATWG flat tree. Only the exact `default-slot` proof preserves light children
    /// through a shadow host. An explicitly empty represented tree and the narrow
    /// empty-live-region proof render no light children, while every other shadow host is
    /// an unresolved unknown whose light children must not supply layout or rendering
    /// evidence. This is not a general flat-tree traversal.
    ///
    /// The content of `progress`, `meter`, `canvas`, `video`, `audio` and `iframe` is a
    /// fallback for user agents that do not know them and is never shown (HTML §4.8.5,
    /// §4.8.8, §4.8.9, §4.10.13, §4.10.14, §4.12.5). The content of a `textarea` and a
    /// `select` is shown by the control, not as boxes of the page.
    pub fn visual_children(&self) -> &[Node] {
        if self.light_children_are_rendered() && !shows_no_children(&self.tag) {
            &self.children
        } else {
            &[]
        }
    }

    /// Whether the exact default-slot proof makes the light children the
    /// rendered flat-tree children in unchanged order.
    pub fn light_children_are_rendered(&self) -> bool {
        self.shadow_root
            .as_ref()
            .is_none_or(|root| root.projection == ShadowRootProjection::DefaultSlot)
    }

    /// Whether the shadow evidence proves that the host paints no shadow or
    /// light-child content. This covers only an explicitly empty represented
    /// tree without scoped sheets and the narrow visually empty live-region proof.
    pub fn shadow_tree_is_visually_empty(&self) -> bool {
        self.shadow_root
            .as_ref()
            .is_some_and(|root| match root.projection {
                ShadowRootProjection::EmptyLiveRegion => true,
                ShadowRootProjection::Represented => {
                    root.children.as_ref().is_some_and(Vec::is_empty)
                        && root.style_sheets.as_ref().is_some_and(Vec::is_empty)
                }
                _ => false,
            })
    }

    /// Whether a shadow root exists but its rendered content is not proven by
    /// the narrow consumer contract. Such a host is never a visually empty
    /// leaf.
    pub fn shadow_tree_is_unresolved(&self) -> bool {
        self.shadow_root.is_some()
            && !self.light_children_are_rendered()
            && !self.shadow_tree_is_visually_empty()
    }
}

/// Whether the children of an HTML element with this tag are never boxes of the page.
pub fn shows_no_children(tag: &str) -> bool {
    matches!(
        tag,
        "progress" | "meter" | "canvas" | "video" | "audio" | "iframe" | "textarea" | "select"
    )
}

/// A platform-neutral element kind, independent of the source tag spelling.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ElementRole {
    Container,
    Text,
    Image,
    Button,
    TextField,
    List,
    ListItem,
    Scroll,
    Link,
    RouteOutlet,
}

/// Provenance for an adapter-assigned element `role`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementRoleProvenance {
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
}

/// A box that wraps exactly one child. Outer layers apply before inner layers so
/// ordered modifiers such as padding-then-background and background-then-padding stay distinct.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Layer {
    pub id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleDeclaration>,
    /// The source modifier or style operation this layer preserves.
    pub from: StyleSource,
    pub children: Vec<Node>,
    pub location: Location,
}

/// A use of a component in the model. Prop names match the target's `prop` slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// Records applied in source order before the trailing named props and JSX body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prop_sources: Vec<Expr>,
    pub id: String,
    pub component: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Text {
    pub id: String,
    pub parts: Vec<Expr>,
    pub location: Location,
}

/// UI that depends on a value: `if`, `&&`, ternaries, `switch`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Branch {
    pub id: String,
    pub on: Expr,
    pub arms: Vec<Arm>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Arm {
    pub when: Match,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    Equals(Value),
    Truthy(bool),
    Otherwise,
}

/// UI repeated for each item of a collection. Children are the per-item template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct List {
    pub id: String,
    pub source: Expr,
    /// Name the source gives the item, for display.
    pub item: String,
    pub item_type: TypeRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Expr>,
    pub children: Vec<Node>,
    pub location: Location,
}

/// Renders UI content held by a `node`-typed slot.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Outlet {
    pub id: String,
    pub slot: String,
    pub location: Location,
}

/// One statement in a bounded local function body. Mutation statements are explicit so
/// evaluation can reject writes to values not created by the current function-body evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProgramStatement {
    Declare {
        pattern: BindingPattern,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Expr>,
        mutable: bool,
    },
    Assign {
        name: String,
        value: Expr,
    },
    Evaluate {
        expression: Expr,
    },
    If {
        condition: Expr,
        consequent: Vec<ProgramStatement>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        alternate: Vec<ProgramStatement>,
    },
    ForOf {
        pattern: BindingPattern,
        source: Expr,
        body: Vec<ProgramStatement>,
    },
    /// A bounded classic `for` loop. `init` and `update` use the same statement forms as
    /// the enclosing program; evaluation rejects control-flow statements in either part.
    For {
        init: Vec<ProgramStatement>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Expr>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        update: Vec<ProgramStatement>,
        body: Vec<ProgramStatement>,
    },
    Continue,
    Break,
    Return {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Expr>,
    },
    Push {
        target: Expr,
        values: Vec<Expr>,
    },
    SetAdd {
        target: Expr,
        value: Expr,
    },
    MapSet {
        target: Expr,
        key: Expr,
        value: Expr,
    },
}

/// A positional render-function parameter. Object patterns are bounded to one level of
/// `key: localName` destructuring; anything else stays a placeholder in the adapter.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum BindingPattern {
    Identifier {
        name: String,
    },
    Object {
        properties: BTreeMap<String, String>,
        /// Remaining own properties not named in `properties`, bound as a new object.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest: Option<String>,
        /// Closed literal default initializers keyed by the public property name. They are
        /// used only when the property is absent or `undefined`.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        defaults: BTreeMap<String, Value>,
        /// Properties whose default initializer is outside the closed literal subset. When
        /// such a property is absent or `undefined`, its binding stays unknown.
        #[serde(
            rename = "unsupportedDefaults",
            alias = "unsupported_defaults",
            default,
            skip_serializing_if = "BTreeSet::is_empty"
        )]
        unsupported_defaults: BTreeSet<String>,
    },
    /// One-level array destructuring. Missing elements bind `undefined`; `rest` receives
    /// the remaining elements as a new array.
    Array {
        items: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest: Option<String>,
    },
    /// A parameter or local destructuring default. `default` is present only for a closed
    /// literal initializer; `null` means the initializer is outside the bounded proof subset,
    /// so an absent input keeps the binding unknown rather than receiving a guessed value.
    Default {
        pattern: Box<BindingPattern>,
        default: Option<Value>,
    },
    /// A final function rest parameter. Expansion collects all remaining positional arguments
    /// into a new array; it never guesses a value for an omitted earlier argument.
    Rest {
        name: String,
    },
}

/// A render-function value template. `children` is the function body's UI template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenderFunction {
    pub id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<BindingPattern>,
    pub children: Vec<Node>,
    pub location: Location,
}

/// A render-prop invocation. Arguments are positional and evaluated only as model
/// expressions; no application code runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Invoke {
    pub id: String,
    pub callee: Expr,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<Expr>,
    pub location: Location,
}

/// A bounded `React.createElement` call. `tag` may be a literal intrinsic name or a
/// model expression; the renderer resolves only modeled values and otherwise uses a placeholder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateElement {
    pub id: String,
    pub tag: Expr,
    /// The tag expression is a supplied React element and `props` are delegated onto it
    /// by a documented render-delegation rule rather than by `React.createElement`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub render_delegate: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    pub location: Location,
}

/// Source the adapter could not map. Drawn as a labeled placeholder.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Placeholder {
    pub id: String,
    pub reason: String,
    /// Short renderer-facing label for the unresolved input or expression head.
    /// The full reason remains the diagnostic text and is never re-parsed for display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub location: Location,
}

/// Exact byte-concatenation evidence for one retained stylesheet. `stylesheet` is a
/// constituent artifact; `artifact` is the combined artifact whose exact bytes contain it.
/// This is build-output provenance only: it does not itself say the combined artifact applies.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StylesheetContainerProof {
    /// Project-relative retained constituent stylesheet.
    pub stylesheet: String,
    /// Lowercase hex SHA-256 of the exact constituent bytes.
    pub stylesheet_sha256: String,
    /// Project-relative combined artifact containing the constituent.
    pub artifact: String,
    /// Lowercase hex SHA-256 of the exact combined artifact bytes.
    pub artifact_sha256: String,
}

/// Local compiled sheets for HTML documents with different cascade orders.
/// Inline sources store their CSS slice plus optional source offsets, or legacy masked text.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyles {
    pub sources: Vec<PageStyleSource>,
    pub groups: Vec<PageStyleGroup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyleOffset {
    pub byte: u32,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyleSource {
    pub file: String,
    pub css: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<PageStyleOffset>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PageStyleGroup {
    pub documents: Vec<String>,
    pub order: Vec<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_sheets: Vec<BuiltCssUnknownSheet>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_faces: Vec<FontFace>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_palette_values: Vec<FontPaletteValues>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub external_stylesheets: Vec<String>,
}

impl PageStyles {
    pub const MAX_BYTES: usize = 16 * 1024 * 1024;
    pub const MAX_SHEETS: usize = 256;
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentStyle {
    /// Mutually exclusive with a shared cascade. Removed when selecting the target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page_styles: Option<PageStyles>,
    /// Ordered display declarations from the local stylesheets linked by each screen's document.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub display_classes: BTreeMap<String, Vec<ClassDisplay>>,

    /// Declarations effective on the document root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<DocumentElementStyle>,
    /// Declarations effective on the document body element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<DocumentElementStyle>,
    /// Root font size selected by expansion for the target viewport. Renderers use this
    /// proven value for `rem` and the initial `em`; when it is absent the root font size
    /// is unproven and the renderer fallback must remain visibly marked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_font_size: Option<Length>,
    /// Document colour scheme selected by expansion from proven root `colorScheme`
    /// declarations. When it is absent the scheme is unproven and renderer fallbacks
    /// must remain visibly marked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    /// External stylesheets declared by the document HTML. These are facts needed for
    /// resources such as web fonts; the renderer must not execute the document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub external_stylesheets: Vec<String>,
    /// Remote stylesheet responses static extraction read for the document, with the same
    /// provenance shape as executed-document remote resources. The content-addressed asset
    /// lets a renderer or audit replay the exact bytes without network access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote_resources: Vec<RemoteResource>,
    /// Screen-scoped evidence about style-bearing input observed in served documents.
    /// Extraction writes the facts even when it cannot model the referenced styles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style_evidence: Vec<ScreenStyleEvidence>,
    /// Web font faces declared by stylesheets. Local and materialized remote sources are
    /// content-addressed archive assets; the renderer never fetches a remote font itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_faces: Vec<FontFace>,
    /// `@font-palette-values` rules declared by the same stylesheets, in source order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_palette_values: Vec<FontPaletteValues>,
    /// Exact byte-concatenation proofs from build output, keyed by the retained constituent
    /// stylesheet they describe. A consumer may treat the constituent as represented when the
    /// combined artifact itself is the loaded sheet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stylesheet_containers: Vec<StylesheetContainerProof>,
    /// Static mount ancestor chain from the entry HTML document, ordered outermost-first
    /// from `html` through the element passed to the UI root mount. Absent means the chain
    /// is unproven; present entries are facts of the parsed document, with `closed`
    /// recording whether executable client scripts leave them runtime-closed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mount_ancestors: Vec<DocumentElementFacts>,
}

/// A kind of style-bearing source evidence observed in a served web document.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleEvidenceKind {
    ClassAttribute,
    StyleAttribute,
    StylesheetLink,
    StyleElement,
    StylesheetImport,
    IncompleteDocument,
    UnprovenScript,
}

/// A stylesheet in the served document whose rules extraction could not read.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnreadableStylesheet {
    pub href: String,
    pub reason: String,
}

/// A stylesheet in the served document whose text extraction could read.
/// `file` is the resolved project-relative stylesheet, or the containing HTML
/// document for an inline sheet. `cascadeFile` is additive extraction provenance
/// for a serialized sheet stored under a synthetic model file. Inline sheets use
/// `sourceStart`/`sourceEnd` byte offsets in `file` when those are known.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReadableStylesheet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cascade_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_start: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_end: Option<u32>,
}

/// Style-bearing input evidence scoped to one screen's served document.
/// `observed` is input evidence, not a cascade decision; `unreadableStylesheets`
/// lists sheets whose rules are absent because they could not be read.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScreenStyleEvidence {
    pub screen: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observed: Vec<StyleEvidenceKind>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable_stylesheets: Vec<UnreadableStylesheet>,
    /// Readable initial stylesheets. These are document facts used to detect
    /// sheets whose rules never entered the cascade; they are not decisions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readable_stylesheets: Vec<ReadableStylesheet>,
}

impl DocumentStyle {
    /// Whether no document fact is present. Expansion uses this after target-specific filtering.
    pub fn is_empty(&self) -> bool {
        self.display_classes.is_empty()
            && self.root.is_none()
            && self.body.is_none()
            && self.root_font_size.is_none()
            && self.color_scheme.is_none()
            && self.external_stylesheets.is_empty()
            && self.remote_resources.is_empty()
            && self.style_evidence.is_empty()
            && self.font_faces.is_empty()
            && self.stylesheet_containers.is_empty()
            && self.mount_ancestors.is_empty()
    }

    /// Record screen-scoped style input evidence without duplicating a kind or sheet.
    pub fn record_style_evidence(
        &mut self,
        screen: &str,
        observed: Option<StyleEvidenceKind>,
        unreadable: Option<UnreadableStylesheet>,
    ) {
        let index = self
            .style_evidence
            .iter()
            .position(|evidence| evidence.screen == screen)
            .unwrap_or_else(|| {
                self.style_evidence.push(ScreenStyleEvidence {
                    screen: screen.to_owned(),
                    observed: Vec::new(),
                    unreadable_stylesheets: Vec::new(),
                    readable_stylesheets: Vec::new(),
                });
                self.style_evidence.len() - 1
            });
        let evidence = &mut self.style_evidence[index];
        if let Some(kind) = observed
            && !evidence.observed.contains(&kind)
        {
            evidence.observed.push(kind);
            evidence.observed.sort();
        }
        if let Some(sheet) = unreadable
            && !evidence
                .unreadable_stylesheets
                .iter()
                .any(|existing| existing.href == sheet.href)
        {
            evidence.unreadable_stylesheets.push(sheet);
        }
    }

    /// Record one readable initial stylesheet for a screen. File-backed sheets
    /// deduplicate by file and inline byte range; otherwise exact href or
    /// synthetic cascade-file identity deduplicates repeated observations.
    pub fn record_readable_stylesheet(
        &mut self,
        screen: &str,
        observed: Option<StyleEvidenceKind>,
        sheet: ReadableStylesheet,
    ) {
        self.record_style_evidence(screen, observed, None);
        let Some(evidence) = self
            .style_evidence
            .iter_mut()
            .find(|evidence| evidence.screen == screen)
        else {
            return;
        };
        let duplicate = evidence.readable_stylesheets.iter().any(|existing| {
            let same_file = match (&existing.file, &sheet.file) {
                (Some(left), Some(right)) => {
                    left == right
                        && existing.source_start == sheet.source_start
                        && existing.source_end == sheet.source_end
                }
                _ => false,
            };
            let same_href = match (&existing.href, &sheet.href) {
                (Some(left), Some(right)) => left == right && sheet.file.is_none(),
                _ => false,
            };
            let same_cascade_file = match (&existing.cascade_file, &sheet.cascade_file) {
                (Some(left), Some(right)) => {
                    left == right && sheet.file.is_none() && sheet.href.is_none()
                }
                _ => false,
            };
            same_file || same_href || same_cascade_file
        });
        if !duplicate {
            evidence.readable_stylesheets.push(sheet);
        }
    }
}

fn document_element_facts_closed() -> bool {
    true
}

fn document_element_facts_is_closed(closed: &bool) -> bool {
    *closed
}

/// Static facts of one element in the entry HTML document. `classes` is the parsed class
/// attribute as a set; `attributes` includes every static attribute, including `class`.
/// `closed` is false when executable client scripts mean those parsed facts are only the
/// pre-script state rather than a closed runtime proof.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentElementFacts {
    pub tag: String,
    #[serde(
        default = "document_element_facts_closed",
        skip_serializing_if = "document_element_facts_is_closed"
    )]
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, String>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassDisplay {
    pub class_name: String,
    pub declaration: StyleDeclaration,
}

/// Whether the sheet owning a font face was proven applicable to the screen medium.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontFaceScreenApplicability {
    Applies,
    DoesNotApply,
    Unknown,
}

/// Execution-derived screen applicability evidence for one font face. Extraction keeps the
/// font-face fact even when this evidence is absent or unknown; consumers must not install
/// or measure the face unless the status is `applies`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFaceScreenEvidence {
    pub status: FontFaceScreenApplicability,
    /// Settled owner media when execution recorded one, or the static owner media otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    /// Whether the owning HTML style/link element carries an event-handler content attribute.
    /// Static extraction records this machine-readable fact so expansion does not infer it from
    /// a human-facing reason string. Execution-derived evidence may omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_has_event_handler: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StaticFontMediaState {
    Yes,
    No,
    Environment,
}

impl StaticFontMediaState {
    fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Yes, _) | (_, Self::Yes) => Self::Yes,
            (Self::Environment, _) | (_, Self::Environment) => Self::Environment,
            _ => Self::No,
        }
    }

    fn not(self) -> Self {
        match self {
            Self::Yes => Self::No,
            Self::No => Self::Yes,
            Self::Environment => Self::Environment,
        }
    }
}

fn media_list_parts(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quote = None;
    for (index, byte) in input.bytes().enumerate() {
        match byte {
            b'\\' if quote.is_some() => {}
            b'"' | b'\'' => {
                if quote == Some(byte) {
                    quote = None;
                } else if quote.is_none() {
                    quote = Some(byte);
                }
            }
            b'(' if quote.is_none() => depth += 1,
            b')' if quote.is_none() => depth = depth.saturating_sub(1),
            b',' if quote.is_none() && depth == 0 => {
                out.push(&input[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

fn static_font_media_query_state(query: &str) -> StaticFontMediaState {
    let mut query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return StaticFontMediaState::Environment;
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
    let state = if features.is_empty() {
        if medium == "screen" || medium == "all" {
            StaticFontMediaState::Yes
        } else {
            // Print, speech, and media types outside the screen medium do not apply to it.
            StaticFontMediaState::No
        }
    } else {
        StaticFontMediaState::Environment
    };
    if negate { state.not() } else { state }
}

fn static_font_media_state(media: Option<&str>) -> StaticFontMediaState {
    let Some(media) = media else {
        return StaticFontMediaState::Yes;
    };
    if media.trim().is_empty() {
        return StaticFontMediaState::Yes;
    }
    let mut state = StaticFontMediaState::No;
    for part in media_list_parts(media) {
        state = state.or(static_font_media_query_state(part));
        if state == StaticFontMediaState::Yes {
            break;
        }
    }
    state
}

/// Screen applicability provable from the static owner of a stylesheet, before any execution.
/// Event-handler content attributes can rewrite owner state only at runtime, so they make the
/// answer unknown. A feature-bearing media query is also unknown here; expansion may refine it
/// against the target viewport, while a handler-gated sheet must remain unknown statically.
pub fn static_font_sheet_screen_evidence(
    media: Option<&str>,
    owner_has_event_handler: bool,
) -> FontFaceScreenEvidence {
    let media = media.map(str::to_owned);
    if owner_has_event_handler {
        return FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::Unknown,
            media,
            owner_has_event_handler: Some(true),
            reason: Some(
                "the stylesheet owner has an event handler whose effect requires execution"
                    .to_owned(),
            ),
        };
    }
    match static_font_media_state(media.as_deref()) {
        StaticFontMediaState::Yes => FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::Applies,
            media,
            owner_has_event_handler: Some(false),
            reason: None,
        },
        StaticFontMediaState::No => FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::DoesNotApply,
            media,
            owner_has_event_handler: Some(false),
            reason: Some("the stylesheet media does not apply to the screen medium".to_owned()),
        },
        StaticFontMediaState::Environment => FontFaceScreenEvidence {
            status: FontFaceScreenApplicability::Unknown,
            media,
            owner_has_event_handler: Some(false),
            reason: Some(
                "the stylesheet media query requires the target viewport or unsupported media features"
                    .to_owned(),
            ),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFace {
    pub id: String,
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unicode_range: Option<String>,
    /// The face's place among the document's faces in cascade order. Faces are listed by
    /// `id`; font matching prefers a later face (CSS Fonts 4 §5.2), so it needs this order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    /// The face's metrics and settings descriptors (CSS Fonts 4 §4.7–§4.11), as source text.
    #[serde(default, skip_serializing_if = "FontFaceSettings::is_empty")]
    pub settings: FontFaceSettings,
    /// Project-relative stylesheet path or remote stylesheet URL containing this face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet: Option<String>,
    /// Lowercase hex SHA-256 of the stylesheet bytes used for a remote face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet_sha256: Option<String>,
    /// Screen applicability established by executing the owning sheet's load outcome.
    /// Absence means no such proof exists; it is not permission to use the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_evidence: Option<FontFaceScreenEvidence>,
    pub sources: Vec<FontSource>,
    pub origin: Origin,
    pub location: Location,
}

/// The `@font-face` descriptors that change how a loaded face measures and draws. Each is the
/// declared source text; absence means the descriptor's initial value.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFaceSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_adjust: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ascent_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descent_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_gap_override: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_settings: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variation_settings: Option<String>,
}

impl FontFaceSettings {
    /// The settings of one `@font-face` block, read by descriptor name.
    pub fn from_descriptors(get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            size_adjust: get("size-adjust"),
            ascent_override: get("ascent-override"),
            descent_override: get("descent-override"),
            line_gap_override: get("line-gap-override"),
            feature_settings: get("font-feature-settings"),
            variation_settings: get("font-variation-settings"),
        }
    }

    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }
}

/// One `@font-palette-values` rule (CSS Fonts 4 §9.1): a named palette of a font family.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontPaletteValues {
    /// The rule's dashed name, such as `--brand`.
    pub name: String,
    /// The `font-family` descriptor as source text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_palette: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub override_colors: Option<String>,
    /// `override-colors` resolved: each palette entry and its colour. Empty when the
    /// descriptor is absent or invalid.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<PaletteOverride>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stylesheet: Option<String>,
    pub location: Location,
}

/// One entry of `override-colors`: a palette entry index and its colour, `#rrggbb` or
/// `#rrggbbaa`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaletteOverride {
    pub index: u32,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FontSource {
    /// A `local()` entry: a font installed on the viewing machine, named by its full or
    /// PostScript name. The archive holds no bytes for it.
    Local { name: String },
    /// A font file inside the measured project, copied into the archive under `asset`.
    Asset {
        /// Project-relative path with `/` separators.
        path: String,
        /// Content-addressed archive file `asset-<sha256>.<extension>`.
        asset: String,
        /// Lowercase hex SHA-256 of the font bytes.
        sha256: String,
        /// Font byte length. Extraction and archive writes bound this value.
        bytes: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        /// The `tech()` keywords of the entry, in source order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tech: Vec<String>,
        /// License fact read from the font bytes when present; omission means unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        license: Option<String>,
    },
    /// A remote font URL declared by the source. When the bounded build-stage intake could
    /// materialize public bytes, the content-addressed archive fields are present; otherwise
    /// this remains evidence only and archive rendering must not fetch it.
    External {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
        /// The `tech()` keywords of the entry, in source order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tech: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        asset: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sha256: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bytes: Option<u64>,
        /// Final public HTTPS URL after redirects when bytes were materialized.
        #[serde(
            rename = "retrievedUrl",
            default,
            skip_serializing_if = "Option::is_none"
        )]
        retrieved_url: Option<String>,
        /// License fact read from the font bytes when present; omission means unknown.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        license: Option<String>,
    },
}

impl FontSource {
    /// Record the `tech()` keywords of the `src` entry this source came from.
    pub fn set_tech(&mut self, keywords: Vec<String>) {
        match self {
            Self::Local { .. } => {}
            Self::Asset { tech, .. } | Self::External { tech, .. } => *tech = keywords,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentElementStyle {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleDeclaration>,
}

/// Shared cascade evidence for one built stylesheet. The table is data only: evaluating
/// it is a pure consumer decision and unsupported matching features stay explicit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssCascade {
    pub version: u32,
    /// Fixed browser-engine support baseline used to evaluate engine-dependent
    /// `@supports` evidence. Absent in models written before this additive field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_baseline: Option<BuiltCssSupportBaseline>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<BuiltCssLayer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<BuiltCssRule>,
    /// Valid `@property` registrations. Values stay raw token text because custom
    /// properties do not have a platform style type of their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub registered_properties: Vec<BuiltCssRegisteredProperty>,
    /// `@keyframes` blocks and the enumerable CSS properties they animate. Consumers
    /// treat duplicate names and unknown property sets conservatively.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyframes: Vec<BuiltCssKeyframes>,
    /// Interned ordered candidate-rule sets referenced by declaration cascade evidence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidate_sets: Vec<BuiltCssCandidateSet>,
    /// Union of every unsupported selector, media or at-rule feature in the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub match_limits: Vec<String>,
    /// Active author stylesheets whose rules could not be read, in document order.
    /// Each is an unknown cascade participant at its position; see
    /// [`BuiltCssUnknownSheet`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown_sheets: Vec<BuiltCssUnknownSheet>,
}

/// An active author stylesheet whose rules are unknown. Its rules may target any
/// element and property with any selector specificity, importance and cascade layer,
/// so no author declaration it could outrank is a proven winner while it applies.
/// `when` holds standards-level media facts bounding where the sheet applies: the
/// sheet contributes no rules when any condition is proven false. An empty `when`
/// means the sheet is unbounded.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssUnknownSheet {
    /// Zero-based position of the owning sheet among the document's sheets.
    pub position: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    /// Why the sheet's rules are unknown.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<BuiltCssMediaCondition>,
}

/// Browser engine whose versioned clean-room support data proved or disproved
/// engine-dependent CSS feature queries. Other engines are future additive states.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltCssSupportEngine {
    Chromium,
}

/// Versioned support-data provenance for cascade evaluation. The data is built into
/// the extractor; consumers never fetch or execute a browser to establish it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssSupportBaseline {
    pub engine: BuiltCssSupportEngine,
    pub data_version: String,
}

/// A valid CSS `@property` registration. `syntax` is the descriptor string contents,
/// not a model type; consumers either prove the parts they support or leave the value unknown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssRegisteredProperty {
    pub name: String,
    pub syntax: String,
    pub inherits: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_value: Option<String>,
    pub location: Location,
}

/// One `@keyframes` block. `properties` is the sorted set of enumerable longhand CSS
/// properties declared by the block after shorthand expansion, including custom
/// property writes. Consumers must also guard substitutions that read those writes.
/// `propertiesUnknown` means the set may be incomplete and requires an unknown scope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssKeyframes {
    pub name: String,
    pub source_order: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub properties_unknown: bool,
    /// One explicit unconditional 0% translation, in px or rem.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconditional_start_translation: Option<TranslateAxes>,
    /// Complete, unconditional 100% transform endpoint, only for one px translation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconditional_end_translation: Option<TranslateAxes>,
    /// The keyframe blocks in source order, present only when the rule parsed without
    /// error, depends on nothing but `when` and `layer`, and every block selector is a
    /// proven offset list. Readers that need a keyframe's own values, such as the final
    /// values of a finished animation that fills forwards, read them here; an absent list
    /// proves nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frames: Vec<BuiltCssKeyframe>,
    /// The rule is `@-webkit-keyframes`, which a browser uses only when no `@keyframes`
    /// rule has the name. Other vendor spellings are not recorded: browsers ignore them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub webkit_prefixed: bool,
    /// Cascade layer of the rule. Of several rules with one name the one in the last layer
    /// counts, and one outside of layers before all others (CSS Cascade 5 §6.4.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// Media conditions around the rule. It exists only where all of them hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<BuiltCssMediaCondition>,
    pub location: Location,
}

/// One keyframe block (CSS Animations 1 §3): its offsets as fractions of the iteration in
/// selector order (`from` is 0, `to` is 1) and its declarations as the cascade parsed
/// them. Declarations marked important are ignored by keyframes and kept only as evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssKeyframe {
    pub offsets: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub declarations: Vec<BuiltCssDeclaration>,
}

/// One interned ordered set of rule ids. Identical sets are stored once so declaration
/// evidence can carry a small reference instead of repeating every rule id.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssCandidateSet {
    pub id: String,
    pub rule_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssLayer {
    pub name: String,
    pub order: u32,
}

/// One selector/importance participant in the built-CSS cascade. When a source rule has
/// a selector list or mixed declaration importance, it is represented by one participant
/// per alternative/importance group so the cascade fields remain exact.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssRule {
    pub id: String,
    /// Selector text exactly as written for this alternative.
    pub selector: String,
    pub selector_ast: CssSelectorAst,
    /// CSS specificity as `(id, class, type)` counts.
    pub specificity: [u32; 3],
    /// Cascade layer name. Absent means unlayered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    pub source_order: u32,
    pub important: bool,
    /// Nested media/query conditions that all must hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<BuiltCssMediaCondition>,
    /// Nested size container-query conditions that all must hold. Each evaluates against
    /// the element's own nearest eligible query container, which can differ per condition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub containers: Vec<BuiltCssContainerCondition>,
    /// Unsupported matching facts for this rule. Their absence can never mean certainty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub match_limits: Vec<String>,
    pub declarations: Vec<BuiltCssDeclaration>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaHover {
    None,
    Hover,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaPointer {
    None,
    Coarse,
    Fine,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaReducedMotion {
    NoPreference,
    Reduce,
}

/// Selected contrast preference for compiled CSS and browserless matchMedia.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaContrast {
    NoPreference,
    More,
    Less,
    Custom,
}

impl MediaContrast {
    pub fn from_keyword(value: &str) -> Option<Self> {
        match value {
            "no-preference" => Some(Self::NoPreference),
            "more" => Some(Self::More),
            "less" => Some(Self::Less),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// The selected media query result, independent of palette substitution.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MediaForcedColors {
    None,
    Active,
}

impl MediaForcedColors {
    pub fn from_keyword(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "active" => Some(Self::Active),
            _ => None,
        }
    }
}

/// Boolean size-query logic for one `@container` prelude (CSS Containment 3 §4.4).
/// Width leaves are structured lengths. Unsupported leaves stay explicit because they
/// can affect both tri-state evaluation and query-container eligibility; evaluation
/// never treats an undecidable leaf as false.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum BuiltCssContainerLogic {
    #[serde(rename_all = "camelCase")]
    Width {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_width: Option<Length>,
        /// True for a strict lower bound from a range comparison (`width > x`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        min_width_exclusive: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_width: Option<Length>,
        /// True for a strict upper bound from a range comparison (`width < x`).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        max_width_exclusive: bool,
        /// True when the width facts query the logical inline size rather than the
        /// physical width; evaluation then requires a proven horizontal writing mode.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        inline_size: bool,
    },
    Unsupported {
        reason: String,
    },
    Not {
        query: Box<BuiltCssContainerLogic>,
    },
    And {
        queries: Vec<BuiltCssContainerLogic>,
    },
    Or {
        queries: Vec<BuiltCssContainerLogic>,
    },
}

/// Size facts for one `@container` prelude (CSS Containment 3 §4.4). Plain conjunctions
/// keep the legacy `min_width`/`max_width` fields; `logic` carries negation, disjunction
/// and nested boolean structure when they are present.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssContainerCondition {
    /// Exact query text after `@container`, preserved for provenance.
    pub query: String,
    /// Optional container-name filter selecting among ancestor query containers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<Length>,
    /// True when the width facts query the logical inline size rather than the physical
    /// width; evaluation then requires a proven horizontal writing mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inline_size: bool,
    /// Structured boolean query logic for negated, disjoined or nested conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logic: Option<BuiltCssContainerLogic>,
    /// Query features that were recognized but are not compile-time proof input,
    /// such as style queries, height or orientation features.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssMediaCondition {
    /// Exact media query text after `@media`, preserved for provenance.
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<MediaHover>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pointer: Option<MediaPointer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_reduced_motion: Option<MediaReducedMotion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefers_contrast: Option<MediaContrast>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forced_colors: Option<MediaForcedColors>,
    /// Feature names written in Media Queries boolean form, such as
    /// `(prefers-reduced-motion)`. Consumers evaluate them with the same environment
    /// state as the corresponding `name: value` form; unrecognized entries stay unknown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boolean_features: Vec<String>,
    /// Media logic/features that were recognized but are not compile-time proof input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsupported: Vec<String>,
}

/// A small data representation of one complex selector. Compounds are in source order;
/// `combinators[i]` connects `compounds[i]` to `compounds[i + 1]`. When the selector
/// was parsed as a relative selector, `relative_combinator` is the optional leading
/// combinator; its absence carries the descendant default in that context.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssSelectorAst {
    pub compounds: Vec<CssSelectorCompound>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub combinators: Vec<CssCombinator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_combinator: Option<CssCombinator>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parse_error: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CssCombinator {
    Descendant,
    Child,
    AdjacentSibling,
    GeneralSibling,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssSelectorCompound {
    /// Element namespace URI this compound requires. Set when the stylesheet declares a
    /// default namespace (CSS Namespaces 3 §2): type selectors, universal selectors and
    /// compounds without a type selector then match only elements in that namespace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub universal: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<CssAttributeSelector>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pseudo_classes: Vec<CssPseudoClass>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssAttributeSelector {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator: Option<CssAttributeOperator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub case_insensitive: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CssAttributeOperator {
    Equals,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CssPseudoClass {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argument: Option<String>,
    /// Pseudo-elements do not style their originating element, but remain explicit data.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub element: bool,
    /// Selector arguments for `is`, `where`, `not`, `has` and similar functional forms.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selectors: Vec<CssSelectorAst>,
}

/// One source declaration with its longhand expansion. Values are typed where the
/// extractor proves them locally; otherwise the raw text stays in an unresolved value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssDeclaration {
    /// Declaration property as written in CSS, lowercase. This may be a shorthand.
    pub css_property: String,
    /// Important is repeated at declaration level because CSS importance is per declaration.
    pub important: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub longhands: Vec<BuiltCssLonghand>,
    /// Initial-value resets implied by a shorthand when a subvalue is omitted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted_longhand_resets: Vec<BuiltCssLonghand>,
    pub from: StyleSource,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssLonghand {
    pub css_property: String,
    pub value: StyleValue,
}

/// References the interned candidate rules that can participate in one unresolved declaration.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltCssCascadeReference {
    pub candidate_set_id: String,
    pub css_property: String,
    pub proof: BuiltCssCascadeProof,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incompleteness: Vec<BuiltCssCascadeIncompleteness>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltCssCascadeProof {
    DefinitionLocalIncomplete,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BuiltCssCascadeIncompleteness {
    OuterAncestor,
    CallerClasses,
    ConditionalClasses,
    Media,
    UnsupportedSelector,
    UnsupportedMedia,
    CustomProperties,
}

/// Expansion-only evidence for Chromium's dual font-size state. `specifiedPx`
/// is the unclamped input used for `em`, percentage font sizes, and relative
/// keywords; `computedPx` is the inherited/`getComputedStyle` size after any
/// modeled minimum. `absolutelySized` is Chromium's provenance bit: only
/// non-absolutely-sized nonzero values are eligible for the logical minimum.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontSizeEvidence {
    pub specified_px: f64,
    pub computed_px: f64,
    pub absolutely_sized: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleDeclaration {
    pub property: StyleProperty,
    pub value: StyleValue,
    /// CSS importance when this fact comes from an element-attached declaration list.
    /// Absent means the source is not such a list or importance was not proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub important: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    /// Expansion-only evidence for a value evaluated exactly from the expansion
    /// environment. Source extraction leaves this absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<StyleDeclarationProvenance>,
    /// Candidate built-CSS rules for a definition-local cascade proof that stayed incomplete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cascade: Option<BuiltCssCascadeReference>,
    /// Font-size specified/computed provenance recorded by expansion. Source
    /// extraction leaves this absent because it depends on the expansion environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_evidence: Option<FontSizeEvidence>,
    pub from: StyleSource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleDeclarationProvenance {
    /// The value was evaluated exactly from the expansion viewport and proven root font size.
    Viewport,
    /// The value was evaluated exactly from the modeled CSS environment. When viewport
    /// units also take part, this variant still records that environment substitution was required.
    Environment,
    /// No declaration applies to the element; expansion copied the parent's value
    /// (CSS Cascade 5 §7.2). Recorded for the inherited vector styles, so that a drawing
    /// can leave them to its own inheritance: an element a `use` instantiates takes them
    /// from the `use`, not from where it is defined (SVG 2 §5.6.2).
    Inherited,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleSource {
    pub syntax: StyleSyntax,
    pub text: String,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StyleSyntax {
    /// Stylesheet classes applied to an element.
    Class,
    /// Inline style objects or attributes.
    Inline,
    /// SwiftUI modifiers and Compose `Modifier` chains.
    Modifier,
    /// Rules from CSS files and CSS Modules.
    Stylesheet,
    /// Theme objects and design-token files.
    Theme,
    /// User-agent declarations supplied by the embedding engine rather than the project.
    UserAgent,
}

/// Style the adapter saw but could not map onto neutral properties.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnresolvedStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub css_property: Option<String>,
    pub syntax: StyleSyntax,
    pub text: String,
    pub reason: String,
    pub location: Location,
}

/// A winning declaration for a CSS property outside the neutral StyleProperty vocabulary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnmodeledStyle {
    /// Bounded value after custom-property substitution. The original declaration
    /// and its unresolved status remain available to every reader.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub substituted_value: Option<String>,
    pub css_property: String,
    pub syntax: StyleSyntax,
    pub text: String,
    pub affects_paint: bool,
    pub affects_layout: bool,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StyleProperty {
    // Layout
    Display,
    Float,
    Clear,
    GridColumnMinimum,
    Order,
    OverflowX,
    Direction,
    AlignItems,
    JustifyContent,
    Wrap,
    Grow,
    Shrink,
    FlexBasis,
    RowGap,
    ColumnGap,
    ColumnCount,
    ColumnWidth,
    ColumnFill,
    ColumnSpan,
    BreakInside,
    // Spacing
    Gap,
    PaddingTop,
    PaddingBottom,
    PaddingStart,
    PaddingEnd,
    MarginTop,
    MarginBottom,
    MarginStart,
    MarginEnd,
    // Size
    Width,
    Height,
    MinWidth,
    MaxWidth,
    MinHeight,
    MaxHeight,
    /// Preferred width-to-height ratio, following CSS Box Sizing aspect-ratio.
    AspectRatio,
    // Color
    Color,
    Background,
    BorderColor,
    Opacity,
    // Typography
    FontFamily,
    FontSize,
    FontWeight,
    FontStyle,
    LineHeight,
    LetterSpacing,
    WordSpacing,
    TextShadow,
    TextAlign,
    TextDecorationLine,
    BorderCollapse,
    CaptionSide,
    VerticalAlign,
    TextTransform,
    WhiteSpace,
    WordBreak,
    OverflowWrap,
    BackdropBlur,
    Position,
    Top,
    Right,
    Bottom,
    Left,
    ZIndex,
    DotRadius,
    DotColor,
    TileWidth,
    TileHeight,
    ShadowX,
    ShadowY,
    ShadowBlur,
    ShadowSpread,
    ShadowColor,
    /// Canonical serialized CSS shadow list. `none` or comma-separated shadow layers.
    BoxShadow,
    BorderTopLeftRadius,
    BorderTopRightRadius,
    BorderBottomRightRadius,
    BorderBottomLeftRadius,

    BorderStyle,
    BorderTopWidth,
    BorderTopColor,
    BorderTopStyle,
    BorderRightWidth,
    BorderRightColor,
    BorderRightStyle,
    BorderBottomWidth,
    BorderBottomColor,
    BorderBottomStyle,
    BorderLeftWidth,
    BorderLeftColor,
    BorderLeftStyle,

    // Radius and border
    BorderRadius,
    BorderWidth,

    // Additive schema-v1 style properties.
    OverflowY,
    WritingDirection,
    BoxSizing,
    GridTemplateColumns,
    GridTemplateRows,
    /// CSS Grid 1 §7.3 grid-template-areas: `none` or a rectangular named area matrix.
    GridTemplateAreas,
    GridAutoFlow,
    GridAutoColumns,
    GridAutoRows,
    GridColumnStart,
    GridColumnEnd,
    GridColumnSpan,
    GridRowStart,
    GridRowEnd,
    GridRowSpan,
    Transform,
    TransformOriginX,
    TransformOriginY,
    Isolation,
    FontOpticalSize,
    LineSpacing,
    ColorScheme,
    JustifyItems,
    JustifySelf,
    AlignSelf,
    AlignContent,
    /// Ordered background fill layers painted behind content.
    FillLayers,
    /// CSS background-clip for the element background painting area.
    BackgroundClip,
    /// CSS appearance control for native form controls.
    Appearance,
    /// CSS visibility controlling whether an element is painted while keeping its layout box.
    Visibility,
    /// CSS tab-size controlling the width of tab characters in preserved whitespace.
    TabSize,
    /// CSS Lists 3 list-style-type: the marker counter style, or `none` for no marker.
    ListStyleType,
    /// CSS Lists 3 list-style-image: the image used as marker contents when valid.
    ListStyleImage,
    /// CSS Lists 3 list-style-position: whether the marker is inside the principal
    /// box's contents or positioned outside it.
    ListStylePosition,
    /// CSS Containment 3 container-type: whether this element is a query container
    /// for inline-axis size queries or for both axes.
    ContainerType,
    /// Line clamping: a positive integer `N` makes this block container a line-clamp
    /// container whose clamp point follows its `N`th descendant in-flow line box
    /// (CSS Overflow 4 §max-lines, §line-clamp-containers). Content after the clamp
    /// point is not painted and does not count toward the automatic block size. The
    /// container establishes an independent block formatting context. `none` means no
    /// line limit. Platform line caps (TextView maxLines, Compose maxLines, UILabel
    /// numberOfLines, SwiftUI lineLimit, Flutter maxLines) express the same concept.
    MaxLines,
    /// CSS Overflow 4 §block-ellipsis: `ellipsis` inserts an ellipsis at the end of the
    /// line box that immediately precedes the clamp point; `no-ellipsis` leaves that line
    /// unchanged. Kept separate from [`StyleProperty::MaxLines`] because every platform
    /// treats the overflow marker as its own setting.
    BlockEllipsis,
    /// CSS Text 3 text-indent: the inline-start offset of the affected formatted lines.
    TextIndent,
    /// CSS Text 4 text-wrap-style as a line-break strategy: greedy, balance or pretty.
    LineBreakStrategy,
    /// CSS Forms 1 field-sizing: whether a form control keeps its default preferred
    /// size or derives its intrinsic size from its content.
    FieldSizing,
    /// CSS Viewport 1 zoom: the element's local zoom factor. Nested factors multiply
    /// into the effective zoom applied to non-percentage used lengths.
    Zoom,
    /// CSS Masking 1 clip-path basic shapes and the CSS 2 §11.1.2 legacy clip: paint-time
    /// clipping of the element's painted output to one or more shapes. The same on-screen
    /// concept covers native clipping inputs (rounded-rect bounds clipping, layer masks,
    /// clip shapes). Clipping never changes layout; hit testing is clipped with paint.
    ClipShape,
    /// CSS Scrollbars Styling 1 scrollbar-width: the thickness of the scroll
    /// indicators on a scroll container (`auto`, `thin` or `none`). The same
    /// on-screen concept covers native scroll-indicator visibility and thickness.
    ScrollbarWidth,
    /// CSS Scrollbars Styling 1 scrollbar-color: `auto` or the thumb and track
    /// colors of the scroll indicators on a scroll container. The colors inherit.
    ScrollbarColor,
    /// CSS Overflow 3 scrollbar-gutter: whether space is reserved for the
    /// inline-axis scroll indicator (`auto`, `stable` or `stable both-edges`).
    ScrollbarGutter,
    /// Resolved glyph-shaping feature settings as a sorted, de-duplicated map. Web
    /// `font-variant-*` and `font-feature-settings` inputs both resolve into this single
    /// concept (CSS Fonts 4 §6–7); platform shaping-feature controls express the same
    /// on-screen meaning.
    FontFeatures,
    /// Resolved font variation axis settings as a sorted, de-duplicated map. Low-level
    /// axis settings and the variation effects of font selection properties resolve into
    /// this single concept (CSS Fonts 4 §7–8).
    FontVariationAxes,
    /// CSS Text Decoration text-decoration-color: the color of underline, overline and
    /// line-through ink originating from this element. Decoration ink is paint-only.
    TextDecorationColor,
    /// CSS Text Decoration text-decoration-style: solid, double, dotted, dashed or wavy
    /// decoration ink. The same on-screen concept covers native underline stroke patterns.
    TextDecorationStyle,
    /// CSS Text Decoration text-decoration-thickness: the stroke thickness of decoration
    /// ink. Font-dependent automatic values stay unresolved until font metrics prove them.
    TextDecorationThickness,
    /// CSS Text Decoration text-underline-offset: the outward or inward offset of underline
    /// ink from its zero position. Decoration ink is paint-only.
    TextUnderlineOffset,
    /// CSS Text Decoration text-underline-position: the zero position and horizontal side
    /// selection for underline ink. Decoration ink is paint-only.
    TextUnderlinePosition,
    /// CSS Text Decoration text-decoration-skip-ink: whether underline and overline ink is
    /// interrupted where it would cross glyph ink. Decoration ink is paint-only.
    TextDecorationSkipInk,
    /// SVG 2 §13.4.1 fill: the paint inside the outline of a vector shape or text glyph.
    /// The same on-screen concept as a native vector drawable fill color, a shape-layer
    /// fill or a path fill paint. `none` paints nothing; a solid color paints uniformly;
    /// paint servers (`url()` references) and `context-fill`/`context-stroke` stay
    /// unresolved with a precise reason because the model does not represent the
    /// referenced paint server. Painting never changes the element's CSS boxes.
    FillPaint,
    /// SVG 2 §13.4.3 fill-opacity: the alpha multiplier of the interior paint, clamped
    /// to [0, 1] at computed-value time. The same concept as a native fill alpha.
    FillOpacity,
    /// SVG 2 §13.5.1 stroke: the paint along the outline of a vector shape or text
    /// glyph, with the same value space and unresolved bounds as [`StyleProperty::FillPaint`].
    StrokePaint,
    /// SVG 2 §13.5.3 stroke-width: the thickness of the painted outline as a length.
    /// Unitless numbers convert to absolute user-unit lengths (SVG 2 §13.5.3 computed
    /// value); percentages stay symbolic against the normalized diagonal of the current SVG viewport.
    StrokeWidth,
    /// SVG 2 §13.5.4 stroke-linecap: the shape painted at open stroke ends.
    StrokeLineCap,
    /// SVG 2 §13.5.5 stroke-linejoin: the shape painted at stroke corners.
    StrokeLineJoin,
    /// SVG 2 §13.5.5 stroke-miterlimit: the miter extent limit as a multiple of the
    /// stroke width; beyond it a miter join falls back to bevel.
    StrokeMiterlimit,
    /// SVG 2 §13.5.6 stroke-dasharray: the alternating on/off dash pattern along the
    /// outline, or `none` for a continuous stroke. Entries are lengths; unitless numbers
    /// convert to absolute user-unit lengths like the stroke width.
    StrokeDashArray,
    /// SVG 2 §13.5.6 stroke-dashoffset: the distance into the dash pattern where the
    /// stroke starts.
    StrokeDashOffset,
    /// SVG 2 §13.5.2 stroke-opacity: the alpha multiplier of the outline paint, clamped
    /// to [0, 1] at computed-value time.
    StrokeOpacity,
    /// CSS 2.1 §17.5.2 table-layout: whether a table uses the automatic or fixed
    /// table width algorithm.
    TableLayout,
    /// CSS 2.1 §17.6.1 border-spacing: horizontal and vertical spacing between
    /// adjoining cell borders in the separated borders model.
    BorderSpacing,
    /// Replaced-content fitting inside the element's content box: stretch to fill,
    /// scale by aspect ratio to fit inside or cover, keep the natural size, or scale
    /// down only when needed (CSS Images 3 §4.5). The same on-screen concept appears
    /// in native image scale types, content modes and box-fit values. Fitting never
    /// changes the element's layout box.
    ReplacedContentFit,
    /// Replaced-content alignment inside the element's content box after fitting
    /// (CSS Images 3 §4.6). Percentages resolve against the free space on each axis,
    /// so the same value covers native fit alignment and content-mode positions.
    /// Positioning never changes the element's layout box.
    ReplacedContentPosition,
    /// Inline overflow truncation at the end line-box edge of a block container. `clip`
    /// clips the overflowing inline content; `ellipsis` hides end-edge grapheme clusters
    /// and atomic inline-level boxes as needed and places the shared overflow ellipsis
    /// beside the remaining content (CSS Overflow 3 §text-overflow). A custom string is
    /// part of the same concept but remains unresolved unless font glyph coverage proves it.
    InlineTruncation,
    /// CSS Basic User Interface 4 outline-color: the color of the outline painted around
    /// the element outside its border box. Platform- or inversion-dependent forms stay
    /// unresolved until their appearance is proven.
    OutlineColor,
    /// CSS Basic User Interface 4 outline-style: whether and in which pattern the outline
    /// ring is painted. Outlines never affect layout.
    OutlineStyle,
    /// CSS Basic User Interface 4 outline-width: the thickness of the outline ring.
    OutlineWidth,
    /// CSS Basic User Interface 4 outline-offset: the signed distance from the border-box
    /// edge at which the outline ring is drawn.
    OutlineOffset,
    /// An image drawn over the border area in nine slices instead of the border lines (CSS
    /// Backgrounds 3 §5 `border-image`). The same on-screen concept as Android nine-patch
    /// drawables, UIKit resizable images with cap insets, Flutter `centerSlice` and WinUI
    /// `NineGrid`. Paint-only: the border widths still size the box.
    BorderImage,
    /// An image cut into nine slices whose alpha masks the box and its content (CSS Masking 1
    /// §6 `mask-border`, read from `-webkit-mask-box-image`). It masks together with
    /// `maskLayers`. Paint-only.
    MaskBorder,
    /// A mirror image of the box and its content beside one side of its border box
    /// (`-webkit-box-reflect`), seen through an optional nine-slice mask. Paint-only: it
    /// takes no layout space.
    Reflection,

    // Simple styles. Their value space, inheritance and layout effect are the rows of
    // `SIMPLE_STYLES`; keep both in the same order.
    /// SVG 2 §13.4.2 fill-rule: which enclosed regions of a path are inside it. The same
    /// concept as a native path fill type (winding or even-odd).
    FillRule,
    /// CSS Masking 1 clip-rule: the inside rule of a path used as a clip.
    ClipFillRule,
    /// SVG 2 §14.2.4 stop-color: the color of one gradient stop.
    GradientStopColor,
    /// SVG 2 §14.2.4 stop-opacity: the alpha multiplier of one gradient stop.
    GradientStopOpacity,
    /// SVG 2 §11.10.2 text-anchor: which point of a vector text run sits at its position.
    TextAnchor,
    /// SVG 2 §13.8 paint-order: the full back-to-front order of fill, stroke and markers.
    /// Partial inputs are completed to the full order.
    PaintOrder,
    /// SVG 2 §13.9 shape-rendering: the edge quality of vector shapes. `crisp` paints
    /// without antialiasing, as a native antialias flag turned off does.
    EdgeRendering,
    /// SVG 2 §8.12 vector-effect: whether a stroke scales with its shape or keeps the
    /// width it has on screen.
    StrokeScaling,
    /// The color of glyph interiors when it differs from the element's `color` (CSS
    /// Compatibility 1 -webkit-text-fill-color). Decorations keep the element color.
    TextFillColor,
    /// Antialiasing of glyph edges: the platform default, none, grayscale or subpixel.
    GlyphSmoothing,
    /// CSS Inline 3 dominant-baseline: the baseline an element's own text is placed on.
    DominantBaseline,
    /// CSS Inline 3 alignment-baseline: the baseline of an inline or vector text box that
    /// meets its parent's baseline.
    AlignmentBaseline,
    /// CSS Masking 1 mask-type: whether a mask element supplies its luminance or alpha.
    MaskChannel,
    /// SVG 2 §13.7 color-interpolation: the color space of vector gradients and luminance
    /// masks.
    VectorColorInterpolation,
    /// Filter Effects 1 color-interpolation-filters: the color space of one step of a
    /// referenced filter graph.
    FilterColorSpace,
    /// Filter Effects 1 flood-color: the color of a flood or drop-shadow filter step.
    FilterFloodColor,
    /// Filter Effects 1 flood-opacity: the alpha multiplier of the flood color.
    FilterFloodOpacity,
    /// Filter Effects 1 lighting-color: the light color of a lighting filter step.
    FilterLightingColor,
    /// SVG 2 §8.8 x: the left edge of a vector rectangle, image or nested drawing.
    ShapeX,
    /// SVG 2 §8.8 y: the top edge of a vector rectangle, image or nested drawing.
    ShapeY,
    /// SVG 2 §8.6 cx: the horizontal center of a circle or ellipse.
    ShapeCenterX,
    /// SVG 2 §8.6 cy: the vertical center of a circle or ellipse.
    ShapeCenterY,
    /// SVG 2 §8.7 r: the radius of a circle.
    ShapeRadius,
    /// SVG 2 §8.7 rx: the horizontal radius of an ellipse or a rounded rectangle corner.
    ShapeRadiusX,
    /// SVG 2 §8.7 ry: the vertical radius of an ellipse or a rounded rectangle corner.
    ShapeRadiusY,
    /// CSS Transforms 1 transform-box: the box a transform's origin and percentages are
    /// measured against.
    TransformReferenceBox,
    /// The fraction of a vector outline's length where drawing begins. Native progress
    /// rings and path animations use it (Android trimPathStart, Core Animation strokeStart).
    PathTrimStart,
    /// The fraction of a vector outline's length where drawing ends.
    PathTrimEnd,
    /// A shift, in path lengths, applied to both trim fractions.
    PathTrimOffset,
    /// SVG 2 §13.7.2 marker-start: the marker drawn at the first vertex of a path, line,
    /// polyline or polygon, as a same-document reference to a `marker` element.
    PathMarkerStart,
    /// SVG 2 §13.7.2 marker-mid: the marker drawn at every vertex other than the first and
    /// last.
    PathMarkerMid,
    /// SVG 2 §13.7.2 marker-end: the marker drawn at the last vertex.
    PathMarkerEnd,
    /// CSS Fragmentation 4 box-decoration-break: whether borders, padding and background are
    /// cut at a fragment break or repeated on every fragment.
    BoxDecorationBreak,
    /// CSS Borders 4 corner-top-left-shape: the curve inside the corner radius as a
    /// superellipse exponent (1 round, 2 squircle, 0 bevel, -1 scoop). `square` and `notch` are
    /// its limits; `continuous` is the Apple continuous curve.
    CornerTopLeftShape,
    /// CSS Borders 4 corner-top-right-shape: the curve inside the corner radius as a
    /// superellipse exponent (1 round, 2 squircle, 0 bevel, -1 scoop). `square` and `notch` are
    /// its limits; `continuous` is the Apple continuous curve.
    CornerTopRightShape,
    /// CSS Borders 4 corner-bottom-right-shape: the curve inside the corner radius as a
    /// superellipse exponent (1 round, 2 squircle, 0 bevel, -1 scoop). `square` and `notch` are
    /// its limits; `continuous` is the Apple continuous curve.
    CornerBottomRightShape,
    /// CSS Borders 4 corner-bottom-left-shape: the curve inside the corner radius as a
    /// superellipse exponent (1 round, 2 squircle, 0 bevel, -1 scoop). `square` and `notch` are
    /// its limits; `continuous` is the Apple continuous curve.
    CornerBottomLeftShape,
    /// CSS Gaps 1 column-rule-width: the thickness of the line drawn between columns. It takes
    /// no space.
    ColumnDividerWidth,
    /// CSS Gaps 1 row-rule-width: the thickness of the line drawn between rows. It takes no
    /// space.
    RowDividerWidth,
    /// CSS Gaps 1 column-rule-style: the line style between columns.
    ColumnDividerStyle,
    /// CSS Gaps 1 row-rule-style: the line style between rows.
    RowDividerStyle,
    /// CSS Gaps 1 column-rule-color: the line color between columns.
    ColumnDividerColor,
    /// CSS Gaps 1 row-rule-color: the line color between rows.
    RowDividerColor,
    /// CSS Gaps 1 column-rule-inset-cap-start: how far a column divider stops short of an outer
    /// end at its start; negative values extend it.
    ColumnDividerInsetCapStart,
    /// CSS Gaps 1 column-rule-inset-cap-end: how far a column divider stops short of an outer
    /// end at its end; negative values extend it.
    ColumnDividerInsetCapEnd,
    /// CSS Gaps 1 column-rule-inset-junction-start: how far a column divider stops short of a
    /// crossing with another divider at its start; negative values extend it.
    ColumnDividerInsetJunctionStart,
    /// CSS Gaps 1 column-rule-inset-junction-end: how far a column divider stops short of a
    /// crossing with another divider at its end; negative values extend it.
    ColumnDividerInsetJunctionEnd,
    /// CSS Gaps 1 row-rule-inset-cap-start: how far a row divider stops short of an outer end
    /// at its start; negative values extend it.
    RowDividerInsetCapStart,
    /// CSS Gaps 1 row-rule-inset-cap-end: how far a row divider stops short of an outer end at
    /// its end; negative values extend it.
    RowDividerInsetCapEnd,
    /// CSS Gaps 1 row-rule-inset-junction-start: how far a row divider stops short of a
    /// crossing with another divider at its start; negative values extend it.
    RowDividerInsetJunctionStart,
    /// CSS Gaps 1 row-rule-inset-junction-end: how far a row divider stops short of a crossing
    /// with another divider at its end; negative values extend it.
    RowDividerInsetJunctionEnd,
    /// CSS Gaps 1 column-rule-break: where a column divider is interrupted by crossing gaps.
    ColumnDividerBreak,
    /// CSS Gaps 1 row-rule-break: where a row divider is interrupted by crossing gaps.
    RowDividerBreak,
    /// CSS Gaps 1 column-rule-visibility-items: beside which items a column divider segment is
    /// drawn.
    ColumnDividerVisibility,
    /// CSS Gaps 1 row-rule-visibility-items: beside which items a row divider segment is drawn.
    RowDividerVisibility,
    /// CSS Gaps 1 rule-overlap: which divider is on top where both cross.
    DividerOverlap,
    /// CSS Tables 3 empty-cells: whether an empty table cell draws its border and background; a
    /// row of hidden cells has no height.
    EmptyCells,
    /// CSS Overflow 4 overflow-clip-margin: the box edge where `clip` overflow is measured
    /// from.
    OverflowClipBox,
    /// CSS Overflow 4 overflow-clip-margin: how far content may paint past that edge before it
    /// is clipped.
    OverflowClipMargin,
    /// CSS UI 4 resize: the axes a user may drag the box along, shown by a corner handle.
    ResizeHandle,
    /// CSS Transforms 2 perspective: the viewer distance that projects transformed children.
    PerspectiveDistance,
    /// CSS Transforms 2 perspective-origin: the horizontal vanishing point inside the box.
    PerspectiveOriginX,
    /// CSS Transforms 2 perspective-origin: the vertical vanishing point inside the box.
    PerspectiveOriginY,
    /// CSS Transforms 2 transform-style: whether children are flattened into this element or
    /// share its 3D space.
    TransformDepthMode,
    /// CSS Transforms 2 backface-visibility: whether the element shows when its back faces the
    /// viewer.
    BackFaceVisibility,
    /// CSS Transforms 2 transform-origin: the depth of the point a transform turns and scales
    /// around. It is a length; percentages are not allowed.
    TransformOriginZ,
    /// CSS Writing Modes 4 text-orientation: how glyphs stand in a vertical line.
    VerticalGlyphOrientation,
    /// CSS Writing Modes 4 text-combine-upright: which run is squeezed into one upright cell of
    /// a vertical line.
    CombinedUprightText,
    /// CSS Writing Modes 4 unicode-bidi: how the element takes part in bidirectional reordering
    /// together with `writingDirection`.
    BidiMode,
    /// CSS Ruby 1 ruby-position: the side of the base text an annotation sits on.
    RubyPosition,
    /// CSS Ruby 1 ruby-align: how the shorter of base and annotation is spread.
    RubyAlign,
    /// CSS Ruby 1 ruby-overhang: whether an annotation may hang over neighbouring text.
    RubyOverhang,
    /// CSS Fragmentation 4 break-before: a forced or avoided break before the box.
    BreakBefore,
    /// CSS Fragmentation 4 break-after: a forced or avoided break after the box.
    BreakAfter,
    /// CSS Multi-column 2 column-height: the height of one row of columns.
    ColumnHeight,
    /// CSS Multi-column 2 column-wrap: whether overflowing columns start a new row of columns.
    ColumnWrap,
    /// CSS Flexbox 2 flex-line-count: the least number of lines a balanced wrapping row uses.
    BalancedLineCount,
    /// CSS Containment 2 contain: which effects of the content stay inside the box.
    Containment,
    /// CSS Sizing 4 contain-intrinsic-width: the content width a size-contained box pretends to
    /// have. A remembered size (`auto`) does not exist in a first frame, so only its fallback
    /// is kept.
    ContainedIntrinsicWidth,
    /// CSS Sizing 4 contain-intrinsic-height: the content height a size-contained box pretends
    /// to have. A remembered size (`auto`) does not exist in a first frame, so only its
    /// fallback is kept.
    ContainedIntrinsicHeight,
    /// CSS Containment 2 content-visibility: whether the content is laid out and painted at
    /// all.
    ContentVisibility,
    /// CSS Sizing 4 frame-sizing: which axis of an embedded document sizes its frame.
    EmbeddedContentSizing,
    /// CSS Box 4 margin-trim: which edges drop the margins of the children that touch them.
    MarginTrim,
    /// CSS Shapes 1 shape-margin: extra distance between a float shape and the text around it.
    WrapShapeMargin,
    /// CSS Shapes 1 shape-image-threshold: the alpha above which an image pixel belongs to the
    /// float shape.
    WrapShapeImageThreshold,
    /// CSS Shapes 1 shape-outside: the float area that the lines next to a float wrap
    /// around. The value is `none` or a clip shape list of one entry: a basic shape, a
    /// `path`, or a box outline, sized against its reference box. An absent reference box
    /// means the margin box, the shape-outside default. Image and gradient alpha shapes
    /// stay unresolved.
    WrapShape,
    /// The part of a replaced element's image that is shown in its box (CSS Images 5
    /// object-view-box, Core Animation `contentsRect`): `none`, or a clip shape list of one
    /// `inset()`, `xywh()` or `rect()` with no reference box, resolved against the image's
    /// natural size. The view box becomes the element's natural size, and what lies outside
    /// it is not drawn.
    ImageCrop,
    /// The nine-part cut of a content image whose corners keep their size while the rest
    /// stretches or tiles to fill the box: `none` or an image slice value. The image then
    /// fills the content box, so replaced-content fit and position do not apply to it.
    ImageSlice,
    /// Fill layers painted over the content of a box (Android and Compose `foreground`,
    /// Flutter `foregroundDecoration`): `none` or a fill layer list, laid out like
    /// `fillLayers` over the box. They are painted after the box's descendants in tree order,
    /// at the layer of a positioned box without a z-index, so a later positioned box or one
    /// with a positive z-index lies over them.
    ForegroundLayers,
    /// CSS Borders 4 border-shape: the free outline that a box's border, background and
    /// shadow follow instead of its rectangle. `none`, or a clip shape list of one or two
    /// basic shapes. One shape is a path whose border is a stroke of the border width centred
    /// on it, against the box inset by half its border widths by default; the background
    /// fills the path. Two shapes are the outer and inner edges of the border, against the
    /// border box and the padding box by default; the background fills the inner one. Layout
    /// and the content are not affected.
    BoxShape,
    /// CSS Anchor Positioning 1 position-visibility: the conditions under which an anchored box
    /// stays visible.
    PlacementVisibility,
    /// CSS Will Change 1 will-change: the properties the author expects to change. Only the
    /// ones whose non-initial value would make a containing block or a stacking context are
    /// kept, because only those change what a frame shows (CSS Will Change 1 §2.1).
    WillChange,
    /// CSS Scroll Snap 2 scroll-initial-target: `nearest` makes the box decide where its
    /// nearest scroll container starts. The first such box in tree order wins.
    InitialScrollTarget,
    /// Where a scroll container starts without an initial target: the horizontal, then the
    /// vertical alignment of the scrolled content in the scrollport (SwiftUI
    /// `defaultScrollAnchor`, Android `stackFromBottom`). CSS starts at `start start`.
    InitialScrollPosition,
    /// CSS Scroll Snap 1 scroll-snap-type: the axes a scroll container snaps on and how
    /// strictly.
    ScrollSnapType,
    /// CSS Scroll Snap 1 scroll-snap-align: the block-axis, then the inline-axis edge of the
    /// box that its scroll container snaps to.
    ScrollSnapAlign,
    /// CSS Scroll Snap 1 scroll-padding-top: how far the top of the snapport is inset from
    /// the scrollport.
    ScrollPaddingTop,
    /// CSS Scroll Snap 1 scroll-padding-right.
    ScrollPaddingRight,
    /// CSS Scroll Snap 1 scroll-padding-bottom.
    ScrollPaddingBottom,
    /// CSS Scroll Snap 1 scroll-padding-left.
    ScrollPaddingLeft,
    /// CSS Scroll Snap 1 scroll-margin-top: how far the snap area of the box extends past its
    /// top border edge.
    ScrollMarginTop,
    /// CSS Scroll Snap 1 scroll-margin-right.
    ScrollMarginRight,
    /// CSS Scroll Snap 1 scroll-margin-bottom.
    ScrollMarginBottom,
    /// CSS Scroll Snap 1 scroll-margin-left.
    ScrollMarginLeft,
    /// CSS Overflow 5 scroll-marker-group: whether a scroll container gets a group of scroll
    /// markers before or after its content.
    ScrollMarkerGroup,
    /// CSS Anchor Positioning 1 anchor-name: the names other boxes use to anchor to this box.
    AnchorName,
    /// CSS Anchor Positioning 1 anchor-scope: the anchor names, or all of them, that only
    /// descendants of this box can find.
    AnchorScope,
    /// CSS Anchor Positioning 1 position-anchor: the default anchor of a positioned box.
    /// `normal` is `auto` when `placementArea` is set and `none` otherwise.
    PlacementAnchor,
    /// CSS Anchor Positioning 1 position-area: the cells of the 3×3 grid around the default
    /// anchor that become the containing block of a positioned box.
    PlacementArea,
    /// CSS Anchor Positioning 1 position-try-fallbacks: the placements tried in order when the
    /// box overflows its containing block.
    PlacementFallbacks,
    /// CSS Anchor Positioning 1 position-try-order: which fallback is tried first.
    PlacementFallbackOrder,
    /// CSS Position 4 overlay: `auto` renders the box in the top layer, above the whole
    /// document, against the viewport and outside every ancestor clip. Open popovers and
    /// modal dialogs get it from the user-agent sheet.
    TopLayer,
    /// How the element mixes with what is behind it: the CSS Compositing 2 blend modes and the
    /// Porter-Duff operators of native canvases.
    BlendMode,
    /// CSS Images 3 image-rendering: how a scaled image is resampled.
    ImageSampling,
    /// CSS Images 3 image-orientation: the quarter turns and mirroring applied to image pixels
    /// before layout.
    ImageOrientation,
    /// Image pixels per layout unit of a content image (UIKit and SwiftUI image `scale`, Core
    /// Animation `contentsScale`): the natural size is the pixel size divided by it. Chrome
    /// draws no CSS image-resolution, so web input never sets it.
    ImageResolution,
    /// CSS Color HDR 1 dynamic-range-limit: how far content may exceed standard white.
    DynamicRangeLimit,
    /// CSS Color Adjustment 1 forced-color-adjust: whether a forced system palette replaces the
    /// element colors.
    SystemColorOverride,
    /// CSS UI 4 accent-color: the accent of native controls; `auto` is the platform accent.
    AccentColor,
    /// CSS Compatibility 1 -webkit-text-stroke-width: the width of a stroke centered on glyph
    /// outlines.
    TextStrokeWidth,
    /// CSS Compatibility 1 -webkit-text-stroke-color: the color of the glyph stroke.
    TextStrokeColor,
    /// The mark that replaces every character of secret text, as in password fields.
    TextMask,
    /// CSS Text 4 hyphens: whether words may break with a hyphen.
    Hyphenation,
    /// CSS Text 4 hyphenate-character: the text shown at a hyphenated break.
    HyphenationCharacter,
    /// CSS Text 4 line-break: how strict the line breaking rules around punctuation are.
    LineBreakStrictness,
    /// The content language that selects glyph variants, line breaking and hyphenation.
    ContentLanguage,
    /// CSS Fonts 4 font-synthesis-weight: whether a missing bold face may be faked.
    FontSynthesisWeight,
    /// CSS Fonts 4 font-synthesis-style: whether a missing slanted face may be faked.
    FontSynthesisStyle,
    /// CSS Fonts 4 font-synthesis-small-caps: whether missing small capitals may be faked.
    FontSynthesisSmallCaps,
    /// CSS Fonts 4 font-synthesis-position: whether missing superscript and subscript glyphs
    /// may be faked.
    FontSynthesisPosition,
    /// CSS Fonts 4 font-palette: which palette of a color font is used: `normal`, `light`,
    /// `dark`, or the `--name` of an `@font-palette-values` rule of the document.
    FontPalette,
    /// CSS Fonts 5 font-size-adjust: the ratio of the chosen font metric to the used font
    /// size. The used size becomes the computed size times this ratio divided by the first
    /// available font's own ratio; `em` keeps the computed size.
    FontSizeAdjust,
    /// CSS Fonts 5 font-size-adjust: the font metric `fontSizeAdjust` is a ratio of.
    FontSizeAdjustMetric,
    /// CSS Size Adjustment 1 text-size-adjust: the factor for text enlarged on small screens.
    TextSizeAdjust,
    /// CSS Text 4 text-align-last: the alignment of a last line or a line before a forced
    /// break.
    TextAlignLast,
    /// CSS Text 4 text-justify: where justified lines put their extra space.
    TextJustify,
    /// CSS Text 5 text-fit: whether text is scaled to fill its line. `grow-shrink` is the
    /// native automatic size between two limits.
    TextFit,
    /// The smallest font size fitted text may reach; a percentage is relative to `fontSize`.
    TextFitMinimumSize,
    /// The largest font size fitted text may reach; a percentage is relative to `fontSize`.
    TextFitMaximumSize,
    /// CSS Inline 3 text-box-trim: at which block edges the space around the text metrics is
    /// removed.
    TextBoxTrim,
    /// CSS Inline 3 text-box-edge: the over and under font metrics that `textBoxTrim` trims to.
    TextBoxEdge,
    /// CSS Text Decoration 4 text-emphasis-style: the mark repeated beside every character.
    TextEmphasisMark,
    /// CSS Text Decoration 4 text-emphasis-color: the color of the emphasis marks.
    TextEmphasisColor,
    /// CSS Text Decoration 4 text-emphasis-position: the side of the marks in horizontal and
    /// vertical lines.
    TextEmphasisPosition,
    /// CSS Text Decoration 4 text-decoration-inset: how far a decoration line stops short of
    /// the text start.
    TextDecorationInsetStart,
    /// CSS Text Decoration 4 text-decoration-inset: how far a decoration line stops short of
    /// the text end.
    TextDecorationInsetEnd,
    /// CSS Text 4 text-autospace: the extra space between ideographs and other scripts.
    TextAutospace,
    /// CSS Text 4 text-spacing-trim: where full-width punctuation loses its blank half.
    TextSpacingTrim,
    /// CSS Inline 3 initial-letter: how many lines tall an enlarged first letter is.
    InitialLetterSize,
    /// CSS Inline 3 initial-letter: how many lines that letter sinks into the text.
    InitialLetterSink,
    /// CSS Inline 3 baseline-source: which baseline of an inline-level box is aligned.
    BaselineSource,
    /// CSS Fragmentation 4 orphans: the least number of lines left before a break.
    MinimumLinesBeforeBreak,
    /// CSS Fragmentation 4 widows: the least number of lines carried after a break.
    MinimumLinesAfterBreak,
    /// MathML Core math-style: whether formulas are laid out tall or compact.
    MathStyle,
    /// MathML Core math-shift: how far superscripts are raised.
    MathShift,
    /// The height above the surface that casts a platform shadow (Android `elevation`, WinUI
    /// `Translation.Z`).
    Elevation,
    /// The ambient part of the elevation shadow (Android `outlineAmbientShadowColor`).
    ElevationAmbientColor,
    /// The directional part of the elevation shadow (Android `outlineSpotShadowColor`).
    ElevationSpotColor,
    /// The color that recolors an image or symbol (Android `tint`, UIKit `tintColor` on
    /// template images).
    ContentTintColor,
    /// How `contentTintColor` combines with the image (Android `tintMode`).
    ContentTintMode,
    /// The system material behind the content (SwiftUI `Material`, UIKit `UIBlurEffect`).
    SurfaceMaterial,
    /// The tint of `surfaceMaterial`.
    SurfaceMaterialTint,
    /// How content on a material takes color from it (UIKit `UIVibrancyEffectStyle`).
    ContentVibrancy,
    /// The share of extra line height placed above the glyphs; `proportional` splits it by
    /// ascent and descent (Flutter `TextLeadingDistribution`).
    LeadingDistribution,
    /// The least height of a line box (`NSParagraphStyle.minimumLineHeight`).
    MinLineBoxHeight,
    /// The greatest height of a line box (`NSParagraphStyle.maximumLineHeight`).
    MaxLineBoxHeight,
    /// Whether the first and last line keep room for the tallest glyphs of the font (Android
    /// `includeFontPadding`).
    FontExtentPadding,
    /// Where truncated text shows its ellipsis (Android `ellipsize`, SwiftUI `truncationMode`).
    TruncationPosition,
    /// Whether wrapped text is as wide as its box or its longest line (Flutter
    /// `TextWidthBasis`).
    TextWidthBasis,
    /// Extra space between paragraphs of one text (`NSParagraphStyle.paragraphSpacing`).
    ParagraphSpacing,
    /// The horizontal stretch of glyphs (Android `textScaleX`, `NSAttributedString` expansion).
    GlyphScaleX,
    /// The horizontal shift of glyphs per unit of height; positive leans toward the line end
    /// (`NSAttributedString` obliqueness).
    GlyphSkewX,
    /// Whether letters move closer before text is truncated (SwiftUI `allowsTightening`).
    TruncationTightening,
    /// How a whole subtree is scaled into its box (Flutter `FittedBox`, WPF `Viewbox`);
    /// `normal` does not scale.
    SubtreeFit,
    /// Whether opacity applies to the element as one image or to each drawing step (Android
    /// `hasOverlappingRendering`).
    OpacityCompositing,
    /// How content fades at the edge of a scroll area (SwiftUI `scrollEdgeEffectStyle`, Android
    /// fading edge).
    ScrollEdgeEffect,
    /// The length of that fade (Android `fadingEdgeLength`).
    ScrollEdgeEffectLength,
    /// How the layers of a symbol take their colors (SwiftUI `symbolRenderingMode`).
    SymbolRenderingMode,
    /// The filled share of a variable symbol (SwiftUI `Image(systemName:variableValue:)`).
    SymbolVariableValue,
    /// The track color of a switch, slider or progress control (Android `trackTint`).
    ControlTrackColor,
    /// The thumb color of a switch or slider (Android `thumbTint`).
    ControlThumbColor,
    /// The size class of native controls (SwiftUI `controlSize`).
    ControlSize,
    /// The distance from the top edge to the first text baseline (Android
    /// `firstBaselineToTopHeight`).
    FirstBaselineOffset,
    /// The distance from the last text baseline to the bottom edge (Android
    /// `lastBaselineToBottomHeight`).
    LastBaselineOffset,
    /// The least radius of a corner that follows its container (SwiftUI `ConcentricRectangle`).
    ConcentricCornerMinimum,
    /// Whether content is replaced by placeholder shapes (SwiftUI `redacted(reason:)`).
    ContentRedaction,
    /// Whether the edges of the content are mirrored and blurred outside its box (SwiftUI
    /// `backgroundExtensionEffect`).
    BackgroundExtension,
    /// Whether the drawing is mirrored in right-to-left layouts (Android `autoMirrored`).
    ContentMirroring,
    /// Which sibling receives space first; higher values come first (SwiftUI `layoutPriority`).
    SpacePriority,
    /// The strikethrough color when it differs from `textDecorationColor` (`NSAttributedString`
    /// strikethroughColor).
    LineThroughColor,
    /// The strikethrough line style when it differs from `textDecorationStyle`.
    LineThroughStyle,
    /// The least number of text lines the box keeps room for (Android `minLines`, Compose
    /// `minLines`).
    MinLines,
    /// CSS Masking 1 mask layers: images whose coverage shows or hides the painted output of
    /// the element and its descendants. The same concept as a layer mask on native canvases.
    MaskLayers,
    /// Filter Effects 1 filter: an ordered list of image operations applied to the painted
    /// output of the element and its descendants.
    Filter,
    /// CSS Motion Path 1 offset-path: the path the box is placed on. The value is `none` or a
    /// clip shape list of one entry whose shape is the path and whose reference box is the
    /// coord-box of the element that establishes the containing block.
    OffsetPath,
    /// CSS Motion Path 1 offset-distance: how far along the offset path the anchor point is
    /// placed. Percentages are of the path length.
    OffsetDistance,
    /// CSS Motion Path 1 offset-rotate: `auto` turns the box to the path direction, `reverse`
    /// to the opposite direction, and `fixed` keeps only `offsetRotateAngle`.
    OffsetRotateMode,
    /// CSS Motion Path 1 offset-rotate: the angle in degrees added to the rotation, clockwise.
    OffsetRotateAngle,
    /// CSS Motion Path 1 offset-anchor: the horizontal point of the box placed on the path.
    /// `auto` is the transform origin; percentages are of the border box width.
    OffsetAnchorX,
    /// CSS Motion Path 1 offset-anchor: the vertical point of the box placed on the path.
    OffsetAnchorY,
    /// CSS Motion Path 1 offset-position: the horizontal start of a path that has none of its
    /// own, as a point in the containing block. `normal` is no start, `auto` the box's own
    /// top-left corner.
    OffsetPositionX,
    /// CSS Motion Path 1 offset-position: the vertical start of the path.
    OffsetPositionY,
    /// Which parts of a blurred box shadow are drawn around the outline (Flutter `BlurStyle`):
    /// fuzzy on both sides, solid inside, outside only, or inside only.
    ShadowBlurStyle,
    /// The amount of fine noise laid over a blurred surface (Compose `BlurRadiusSpec`
    /// `grainIntensity`).
    GrainTexture,
    /// The group of glass elements drawn as one joined shape (SwiftUI `glassEffectUnion`).
    MaterialUnion,
    /// The kind of light that shades the surface (WinUI composition lights).
    SurfaceLighting,
    /// The kind of custom shader that recolors or distorts the drawn element (SwiftUI
    /// `colorEffect`, `distortionEffect`, `layerEffect`).
    ShaderEffect,
    /// The side of its anchor where a native popup, menu or tooltip prefers to sit; it flips to the
    /// other side when that one has no room (Compose `MenuAnchorPosition`, Flutter
    /// `Tooltip.preferBelow`, GTK `Popover` position, WinUI `FlyoutPlacementMode`). `over` covers
    /// the anchor (Android `overlapAnchor`).
    AnchorPlacement,
    /// Edges, centers or baselines of the box tied to lines of other boxes with offsets (Android
    /// `RelativeLayout` and `ConstraintLayout` rules, Auto Layout constraints, GTK
    /// `ConstraintLayout`, Qt `anchors`), as a quoted list `<edge> <target> <target-edge> <offset>,
    /// …`.
    EdgeConstraint,
    /// The safe-area regions the box extends into instead of keeping clear of them, and on which
    /// edges (SwiftUI `ignoresSafeArea`, `edgesIgnoringSafeArea`). `auto` keeps clear of system
    /// bars, cutouts and screen corners.
    SafeAreaInsets,
    /// The named slot of a bar where an item sits (SwiftUI `ToolbarItemPlacement`, Android
    /// `showAsAction`): `start` and `end` of the top bar, its `center` (principal), the `bottom`
    /// bar, the `overflow` menu, the bar above the `keyboard`, or the `status` area.
    SlotPlacement,
    /// The alignment of a box along the depth axis of its container: to the front, the middle or
    /// the back (SwiftUI `DepthAlignment`, `Alignment3D`).
    DepthAlignment,
    /// The axes along which a container shows only the first of its children that fits its room, or
    /// the last one when none fits (SwiftUI `ViewThatFits(in:)`).
    FittingAlternative,
    /// The most items in one line of a wrapping row or column; more items start a new line (Compose
    /// `FlowRow` and `FlowColumn` `maxItemsInEachLine`).
    MaxItemsPerLine,
    /// CSS Overflow 5 `scroll-target-group`: whether the links in the box are the markers of the
    /// scroll targets they point to, so the one for the current target is selected.
    ScrollMarkers,
    /// The side of the scroll area where the vertical scrollbar sits, then that of the horizontal
    /// one (Android `verticalScrollbarPosition`, Flutter `ScrollbarOrientation`, GTK `window-
    /// placement`).
    ScrollbarPlacement,
    /// The distance of the scrollbar from the edge of its scroll area at the top (UIKit
    /// `scrollIndicatorInsets`, AppKit `scrollerInsets`).
    ScrollbarInsetTop,
    /// The distance of the scrollbar from the edge of its scroll area at the bottom (UIKit
    /// `scrollIndicatorInsets`, AppKit `scrollerInsets`).
    ScrollbarInsetBottom,
    /// The distance of the scrollbar from the edge of its scroll area at the start (UIKit
    /// `scrollIndicatorInsets`, AppKit `scrollerInsets`).
    ScrollbarInsetStart,
    /// The distance of the scrollbar from the edge of its scroll area at the end (UIKit
    /// `scrollIndicatorInsets`, AppKit `scrollerInsets`).
    ScrollbarInsetEnd,
    /// The outer part of the drawing, such as a shadow, that alignment ignores, at the top (Android
    /// `opticalInset*`, UIKit `alignmentRectInsets`).
    OpticalInsetTop,
    /// The outer part of the drawing, such as a shadow, that alignment ignores, at the bottom
    /// (Android `opticalInset*`, UIKit `alignmentRectInsets`).
    OpticalInsetBottom,
    /// The outer part of the drawing, such as a shadow, that alignment ignores, at the start
    /// (Android `opticalInset*`, UIKit `alignmentRectInsets`).
    OpticalInsetStart,
    /// The outer part of the drawing, such as a shadow, that alignment ignores, at the end (Android
    /// `opticalInset*`, UIKit `alignmentRectInsets`).
    OpticalInsetEnd,
    /// Whether layout rounds the edges of the box and its content to whole device pixels (WinUI
    /// `UseLayoutRounding`, Qt `anchors.alignWhenCentered`). `auto` keeps the platform's rounding.
    PixelSnapping,
    /// The side of a popover where its arrow is drawn, pointing at the source (UIKit
    /// `UIPopoverArrowDirection`, SwiftUI `popover(arrowEdge:)`).
    PopoverArrowEdge,
    /// How strongly the rows of a wheel picker bend away: the diameter of the wheel divided by the
    /// size of the viewport along the scroll axis (Flutter `diameterRatio`, 2 by default there).
    /// `none` is a flat list.
    WheelCurvature,
    /// CSS Grid 3 [`fit-tolerance`](https://drafts.csswg.org/css-grid-3/#propdef-fit-tolerance):
    /// how much shorter another masonry lane may be before an item moves to it instead of the next
    /// lane in order.
    MasonryTolerance,
    /// The number of copies of the content, the first in place and each next one moved and
    /// recolored by a fixed step (Core Animation `CAReplicatorLayer.instanceCount`).
    RepeatedCopies,
    /// The enlargement of the content seen under a lens area (Flutter
    /// `ListWheelScrollView.magnification`, `RawMagnifier.magnificationScale`). 1 shows it
    /// unchanged.
    LensMagnification,
    /// CSS Writing Modes 4 `writing-mode`: whether lines run horizontally and stack top to
    /// bottom, or run vertically and stack right to left or left to right. Inherited.
    WritingMode,
    /// CSS Text 4 `hanging-punctuation`: which punctuation at the start or end of a line is
    /// placed outside the line box. Inherited.
    HangingPunctuation,
    /// CSS Line Grid 1 `line-snap`: whether the lines of the box snap to a line grid, by
    /// their baselines or by their whole height. Inherited.
    LineGridSnap,
    /// CSS Text 4 `wrap-inside`: whether a line break inside the box is avoided while there
    /// is another place to break.
    AvoidLineBreakInside,
    /// The room between a symbol list marker and the content of its item, as a native text
    /// list's bullet padding sets it. `auto` keeps the CSS marker geometry. Inherited.
    ListMarkerGap,
    /// The side of a symbol list marker's shape (`disc`, `circle`, `square`), as a native text
    /// list's bullet size sets it. `auto` keeps the CSS marker geometry. Inherited.
    ListMarkerSize,
    /// The explicit tab stops of a paragraph, as a native text system's paragraph style
    /// lists them: an alignment and a position from the start of the line for each. Past
    /// the last stop, tabs advance by `tabSize`. Inherited.
    TabStops,
    /// Which characters that draw nothing a native text system shows with a visible mark:
    /// spaces, tabs, line breaks and control characters, as a text view's option to show
    /// invisible or control characters sets it. Inherited.
    InvisibleCharacterMarks,
    /// The form of a symbol (SwiftUI `symbolVariant`): enclosed, filled or slashed.
    SymbolVariant,
    /// The color of the second layer of a palette symbol (SwiftUI `foregroundStyle(_:_:)`).
    SymbolSecondaryColor,
    /// The color of the third layer of a palette symbol.
    SymbolTertiaryColor,
    /// Text that looks pressed into the surface (`NSAttributedString.TextEffectStyle`).
    TextLetterpress,
    /// CSS Text 4 hyphenate-limit-chars: the fewest letters of a hyphenated word, and of its
    /// parts before and after the hyphen.
    HyphenationLimits,
    /// One advance width for every glyph (`NSFontDescriptor.AttributeName.fixedAdvance`).
    FixedGlyphAdvance,
    /// Whether scripts with tall marks use their full or their compact glyphs (Android
    /// `elegantTextHeight`).
    TallScriptGlyphVariant,
    /// CSS Text Decoration 4 text-decoration-skip-spaces: the spaces decoration lines leave
    /// out (`NSUnderlineStyle.byWord`).
    TextDecorationSkipSpaces,
    /// The color of the text cursor (CSS UI 4 caret-color, Flutter `cursorColor`). `auto` is
    /// the color of the text.
    CaretColor,
    /// CSS UI 4 caret-shape: the form of the text cursor.
    CaretShape,
    /// The width of the text cursor (Flutter `cursorWidth`).
    CaretWidth,
    /// The height of the text cursor (Flutter `cursorHeight`).
    CaretHeight,
    /// The corner radius of the text cursor (Flutter `cursorRadius`).
    CaretCornerRadius,
    /// How high the highlight of selected text is (Flutter `BoxHeightStyle`).
    SelectionHighlightHeight,
    /// How wide the highlight of selected text is (Flutter `BoxWidthStyle`).
    SelectionHighlightWidth,
    /// The number of marks along a slider or level bar (`NSSlider.numberOfTickMarks`).
    TickMarks,
    /// The side of the marks (`NSSlider.TickMarkPosition`).
    TickMarkSide,
    /// The outline a vector shape draws: one path in user units (SVG 2 §9.3 [`d`](https://www.w3.org/TR/SVG2/paths.html#TheDProperty),
    /// Android `pathData`, Compose `PathData`, SwiftUI `Shape.path(in:)`), or `none`.
    PathData,
    /// The user-space rectangle a vector drawing maps onto its box (SVG 2 §8.6
    /// [`viewBox`](https://www.w3.org/TR/SVG2/coords.html#ViewBoxAttribute), Android
    /// `viewportWidth`/`viewportHeight`, Compose `ImageVector.viewportWidth`/`viewportHeight`),
    /// or `none`.
    VectorViewBox,
    /// Where a stroke lies across its outline: `-1` entirely inside, `0` centered, `1`
    /// entirely outside, and the fractions between (Flutter `BorderSide.strokeAlign`, SwiftUI
    /// `strokeBorder`).
    StrokeAlignment,
    /// The height of the wave a stroke is drawn as, from its outline to a crest (Compose
    /// `WavyProgressIndicatorDefaults.indicatorAmplitude`). `0` draws the outline itself.
    StrokeWaveAmplitude,
    /// The length of one period of the wave a stroke is drawn as, along its outline (Compose
    /// `WavyProgressIndicatorDefaults` wavelengths).
    StrokeWaveLength,
    /// The edge of a box that a circular cutout is cut into, or `none` (Material bottom app
    /// bar cradle, Flutter `BottomAppBar` notch). The background, border and shadow follow
    /// the cut outline.
    EdgeCutoutEdge,
    /// Where the center of the cutout lies along its edge, from the left end of a top or
    /// bottom edge and from the top end of a left or right edge.
    EdgeCutoutCenter,
    /// The radius of the circle the cutout leaves room for (a docked floating button).
    EdgeCutoutRadius,
    /// The gap kept between that circle and the cut outline (Material `fabCradleMargin`,
    /// Flutter `notchMargin`).
    EdgeCutoutMargin,
    /// The radius of the arcs that join the cut to the straight edge on both sides
    /// (Material `fabCradleRoundedCornerRadius`). `0` meets the edge at a corner.
    EdgeCutoutFilletRadius,
    /// How far the center of the circle lies outside the edge; negative moves it into the
    /// box (Material `fabCradleVerticalOffset`).
    EdgeCutoutOffset,
    /// The horizontal move from one copy of `repeatedCopies` to the next (the translation of
    /// Core Animation `CAReplicatorLayer.instanceTransform`).
    RepeatedCopyOffsetX,
    /// The vertical move from one copy of `repeatedCopies` to the next (the translation of Core
    /// Animation `CAReplicatorLayer.instanceTransform`).
    RepeatedCopyOffsetY,
    /// The scale from one copy of `repeatedCopies` to the next, around the center of the box
    /// (the scale of Core Animation `CAReplicatorLayer.instanceTransform`).
    RepeatedCopyScale,
    /// The clockwise rotation in degrees from one copy of `repeatedCopies` to the next, around
    /// the center of the box (the rotation of Core Animation
    /// `CAReplicatorLayer.instanceTransform`).
    RepeatedCopyTurn,
    /// What each next copy of `repeatedCopies` adds to the factor its red is multiplied by,
    /// which is 1 for the first copy (Core Animation `CAReplicatorLayer.instanceRedOffset`).
    RepeatedCopyRedStep,
    /// What each next copy of `repeatedCopies` adds to the factor its green is multiplied by,
    /// which is 1 for the first copy (Core Animation `CAReplicatorLayer.instanceGreenOffset`).
    RepeatedCopyGreenStep,
    /// What each next copy of `repeatedCopies` adds to the factor its blue is multiplied by,
    /// which is 1 for the first copy (Core Animation `CAReplicatorLayer.instanceBlueOffset`).
    RepeatedCopyBlueStep,
    /// What each next copy of `repeatedCopies` adds to its opacity, which is 1 for the first
    /// copy (Core Animation `CAReplicatorLayer.instanceAlphaOffset`).
    RepeatedCopyOpacityStep,
    /// The vertical radius of the top-left corner; `auto` is the horizontal one (CSS
    /// Backgrounds 3 [`border-top-left-radius`](https://www.w3.org/TR/css-backgrounds-3/#propdef-border-top-left-radius),
    /// Flutter `Radius.elliptical`).
    BorderTopLeftRadiusY,
    /// The vertical radius of the top-right corner; `auto` is the horizontal one (CSS
    /// Backgrounds 3 [`border-top-right-radius`](https://www.w3.org/TR/css-backgrounds-3/#propdef-border-top-right-radius),
    /// Flutter `Radius.elliptical`).
    BorderTopRightRadiusY,
    /// The vertical radius of the bottom-right corner; `auto` is the horizontal one (CSS
    /// Backgrounds 3 [`border-bottom-right-radius`](https://www.w3.org/TR/css-backgrounds-3/#propdef-border-bottom-right-radius),
    /// Flutter `Radius.elliptical`).
    BorderBottomRightRadiusY,
    /// The vertical radius of the bottom-left corner; `auto` is the horizontal one (CSS
    /// Backgrounds 3 [`border-bottom-left-radius`](https://www.w3.org/TR/css-backgrounds-3/#propdef-border-bottom-left-radius),
    /// Flutter `Radius.elliptical`).
    BorderBottomLeftRadiusY,
}

/// The winning declaration is known, but CSS math still needs a length basis.
/// Other unresolved reasons (such as uncertain cascade winners) are not this proof.
pub const PENDING_CSS_CALCULATION: &str = "CSS calculation requires cascade-time evaluation";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum StyleValue {
    Length {
        #[serde(serialize_with = "number")]
        value: f64,
        unit: LengthUnit,
    },
    /// A bounded CSS clamp() made of three literal lengths.
    Clamp {
        min: Length,
        preferred: Length,
        max: Length,
    },
    /// A typed CSS math-function expression whose result is a length or a
    /// length-resolving percentage. Subtraction and division are represented
    /// with the specification's Negate and Invert operator nodes.
    LengthExpression {
        expression: LengthExpressionNode,
    },
    /// Horizontal and vertical border spacing in the separated table borders model
    /// (CSS 2.1 §17.6.1). Literal lengths are dimension leaves so calculations keep
    /// the same typed tree as other length math.
    BorderSpacing {
        horizontal: LengthExpressionNode,
        vertical: LengthExpressionNode,
    },
    /// Shadows of the glyphs and their decorations, in back-to-front paint order.
    /// An empty list clears inherited shadows.
    TextShadows {
        layers: Vec<TextShadowLayer>,
    },
    /// Lowercase sRGB hex, `#rrggbb` or `#rrggbbaa`. `css` is the exact CSS
    /// computed-value serialization when a color was computed in a non-sRGB
    /// interpolation space; it is evidence for CSS renderers, while `value`
    /// remains the platform-neutral sRGB approximation.
    Color {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        css: Option<String>,
    },
    Number {
        #[serde(serialize_with = "number")]
        value: f64,
    },
    Keyword {
        value: String,
    },
    /// Ordered grid track definitions.
    Tracks {
        tracks: Vec<GridTrack>,
    },
    /// Rectangular matrix of named grid areas and unnamed null cells (`None`) per
    /// CSS Grid 1 §7.3. Every named area covers a single filled rectangle.
    GridAreas {
        rows: Vec<Vec<Option<String>>>,
    },
    /// Named grid-line or named-area placement per CSS Grid 1 §8.3:
    /// `<custom-ident>` (`index: None, span: false`),
    /// `<integer> <custom-ident>` (`index: Some(n), span: false`), or
    /// `span <integer>? <custom-ident>` (`span: true`).
    GridLine {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<i32>,
        #[serde(default, skip_serializing_if = "is_false")]
        span: bool,
    },
    /// Ordered paint-time transform operations. They do not move the layout box.
    Transforms {
        operations: Vec<TransformOperation>,
    },
    /// Ordered background fill layers in painter order: the first layer is farthest
    /// back and the last layer is closest to the content. An empty list is an explicit
    /// empty fill and resets earlier layers.
    FillLayers {
        layers: Vec<FillLayer>,
    },
    /// Filter functions in the order they apply. An empty list is `none`.
    Filters {
        operations: Vec<FilterOperation>,
    },
    /// One image used as content rather than as a background layer. Intrinsic
    /// dimensions and ratio are expansion resource evidence; their absence means
    /// the resource has not been proven, never a zero size.
    Image {
        paint: FillPaint,
        #[serde(
            default,
            rename = "intrinsicWidth",
            skip_serializing_if = "Option::is_none"
        )]
        intrinsic_width: Option<f64>,
        #[serde(
            default,
            rename = "intrinsicHeight",
            skip_serializing_if = "Option::is_none"
        )]
        intrinsic_height: Option<f64>,
        #[serde(
            default,
            rename = "intrinsicRatio",
            skip_serializing_if = "Option::is_none"
        )]
        intrinsic_ratio: Option<f64>,
    },
    /// Ordered clip shapes. Each entry clips the painted output of the element and its
    /// descendants to one shape, so several entries intersect. The list order does not
    /// change the result.
    ClipShape {
        clips: Vec<ClipShapeClip>,
    },
    /// Scroll-indicator thumb and track colors. Both colors use the same sRGB
    /// representation as [`StyleValue::Color`]; the optional CSS strings retain exact
    /// computed-value serializations for CSS renderers.
    ScrollbarColor {
        thumb: String,
        #[serde(default, rename = "thumbCss", skip_serializing_if = "Option::is_none")]
        thumb_css: Option<String>,
        track: String,
        #[serde(default, rename = "trackCss", skip_serializing_if = "Option::is_none")]
        track_css: Option<String>,
    },
    /// Sorted, de-duplicated glyph-shaping feature settings. Tags and values follow
    /// OpenType feature semantics; the list order is canonical and does not itself
    /// encode precedence.
    FontFeatures {
        settings: Vec<FontFeatureSetting>,
    },
    /// Sorted, de-duplicated font variation axis settings. Values are requests before
    /// font-specific clamping; shaping proves support and clamps against the selected font.
    FontVariationAxes {
        axes: Vec<FontVariationAxis>,
    },
    /// The alternating on/off lengths of a stroked outline's dash pattern (SVG 2
    /// §13.5.6). Odd-count lists are the written pattern; the doubling that makes the
    /// pattern even is a painting-time repetition of this same list, not model data.
    /// Entries are nonnegative lengths; percentages stay symbolic against the normalized
    /// diagonal of the current SVG viewport.
    DashPattern {
        dashes: Vec<LengthSum>,
    },
    /// An image cut into nine regions and drawn around a box (CSS Backgrounds 3 §5
    /// `border-image`, CSS Masking 1 `mask-border`). `slice` cuts the source by four inward
    /// offsets into four corners, four edges and a middle. `width` and `outset` place the
    /// drawing area: its outer edge is the border box moved out by `outset`, and its inner
    /// edge is `width` inside that. Corners are scaled into the corner regions, edges are
    /// stretched, tiled, rounded or spaced along their side as `repeat` says, and the
    /// middle is drawn only with `fill`.
    NineSlice {
        source: FillPaint,
        slice: Box<NineSliceEdges>,
        #[serde(default, skip_serializing_if = "is_false")]
        fill: bool,
        width: Box<NineSliceEdges>,
        outset: Box<NineSliceEdges>,
        repeat: NineSliceRepeatAxes,
    },
    /// The cut of a content image into nine parts (UIKit `capInsets` and
    /// `resizableImage(withCapInsets:resizingMode:)`, Core Animation `contentsCenter`,
    /// Flutter `centerSlice`). `slice` cuts the image as a nine-slice does: numbers are image
    /// pixels and percentages are of the image's size. The image is then drawn over the
    /// content box: the corners keep their natural size, the edges and the middle fill
    /// what is left between them as `repeat` says.
    ImageSlice {
        slice: Box<NineSliceEdges>,
        repeat: NineSliceRepeatAxes,
    },
    /// A mirror image of the box's painting beside it: flipped across the side named by
    /// `direction`, moved `offset` further out (a percentage is of the box's size along
    /// that axis), and seen through `mask`, a nine-slice value, when there is one.
    Reflection {
        direction: ReflectionDirection,
        offset: Length,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mask: Option<Box<StyleValue>>,
    },
    /// A two-axis alignment point. `alignment` is the fraction of the positioning
    /// area's free space (0 start, 0.5 center, 1 end), plus an optional signed length
    /// offset. This is the `<position>` value reduced to axes.
    Position {
        x: FillAxisPosition,
        y: FillAxisPosition,
    },
    /// A design token, with its value when the adapter resolved it.
    Token {
        token: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resolved: Option<Box<StyleValue>>,
    },
    Unresolved {
        text: String,
        reason: String,
        /// Typed value for readers that understand the newer shape. The unresolved
        /// text remains the fallback for readers that do not.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refinement: Option<Box<StyleValue>>,
    },
}

/// The side of the border box a reflection is placed beyond.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReflectionDirection {
    Above,
    Below,
    Left,
    Right,
}

/// One edge amount of a nine-slice value. A number is a multiple: image pixels of the source
/// for a slice, and border widths for a width or an outset. A length is absolute; a
/// percentage is of the source size for a slice and of the drawing area for a width.
/// `auto` is a width taken from the slice, and is valid only there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NineSliceAmount {
    Number(#[serde(serialize_with = "number")] f64),
    Length(LengthSum),
    Keyword(NineSliceKeyword),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NineSliceKeyword {
    Auto,
}

/// The four edge amounts of a nine-slice value, in physical order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NineSliceEdges {
    pub top: NineSliceAmount,
    pub right: NineSliceAmount,
    pub bottom: NineSliceAmount,
    pub left: NineSliceAmount,
}

impl NineSliceEdges {
    pub fn iter(&self) -> impl Iterator<Item = &NineSliceAmount> {
        [&self.top, &self.right, &self.bottom, &self.left].into_iter()
    }
}

/// How the edge and middle slices fill their regions along one axis (CSS Backgrounds 3
/// §5.5): scaled to the region, tiled from its center, tiled after scaling to a whole count,
/// or tiled whole with the remainder shared between the tiles.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NineSliceRepeat {
    Stretch,
    Repeat,
    Round,
    Space,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NineSliceRepeatAxes {
    pub x: NineSliceRepeat,
    pub y: NineSliceRepeat,
}

/// One glyph-shaping feature setting. `tag` is exactly four printable ASCII bytes.
/// A zero value disables the feature; positive values enable it, with values above
/// one selecting among non-boolean feature alternatives where the font defines them.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontFeatureSetting {
    pub tag: String,
    pub value: u32,
}

/// Why a variation axis participates in the resolved axis map. The distinction is
/// resolution evidence, not a separate visual concept: explicit axis settings are
/// strict shaping requests, while font-matching and optical-size values are applied
/// only when the selected font proves the corresponding axis.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontVariationAxisOrigin {
    /// The axis value is implied by font selection properties such as weight, width or style.
    FontMatching,
    /// The axis value is implied by the optical-sizing control.
    OpticalSizing,
    /// The axis value is an explicit low-level or platform-native axis setting.
    Explicit,
}

/// One font variation axis setting. `tag` is exactly four printable ASCII bytes.
/// The value is finite and may be fractional or negative. Entries are sorted by tag
/// and a tag appears at most once in one axis map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontVariationAxis {
    pub tag: String,
    #[serde(serialize_with = "number")]
    pub value: f64,
    pub origin: FontVariationAxisOrigin,
}

/// One grid track in a `tracks` value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GridTrack {
    Length(LengthSum),
    Fraction(FractionTrack),
    Keyword(GridTrackKeyword),
    MinMax(MinMaxTrack),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FractionTrack {
    #[serde(serialize_with = "number")]
    pub fr: f64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GridTrackKeyword {
    Auto,
    MinContent,
    MaxContent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MinMaxTrack {
    pub min: Box<GridTrack>,
    pub max: Box<GridTrack>,
}

/// One ordered paint-time transform operation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TransformOperation {
    Translate(TranslateOperation),
    Scale(ScaleOperation),
    Rotate(RotateOperation),
    /// CSS Transforms 1 §12 `skew()`, `skewX()` and `skewY()`.
    Skew(SkewOperation),
    /// CSS Transforms 1 §12 `matrix(a, b, c, d, e, f)`.
    Matrix(MatrixOperation),
    /// CSS Transforms 2 §12 `rotate3d()`, `rotateX()` and `rotateY()`.
    Rotate3d(Rotate3dOperation),
    /// CSS Transforms 2 §12 `perspective()`.
    Perspective(PerspectiveOperation),
    /// CSS Transforms 2 §12 `matrix3d()`.
    Matrix3d(Matrix3dOperation),
    /// Where the offset transform of CSS Motion Path 1 §2.7 composes among the other
    /// operations: after `transform` and before `scale`, `rotate` and `translate` in
    /// written order (CSS Transforms 2 §6). It is no transform by itself; layout computes
    /// the offset transform from the offset properties.
    Offset(OffsetOperation),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslateOperation {
    pub translate: TranslateAxes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TranslateAxes {
    pub x: Length,
    pub y: Length,
    /// The depth translation of a 3D translation. Percentages are not allowed (CSS
    /// Transforms 2 §12); absent is zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<Length>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScaleOperation {
    pub scale: ScaleAxes,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScaleAxes {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
    /// The depth factor of a 3D scale; absent is one.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub z: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateOperation {
    pub rotate: RotateDegrees,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateDegrees {
    #[serde(serialize_with = "number")]
    pub degrees: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkewOperation {
    pub skew: SkewDegrees,
}

/// Skew angles along the x and y axes, in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkewDegrees {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MatrixOperation {
    pub matrix: AffineMatrix,
}

/// A 2D affine matrix `[a c e; b d f; 0 0 1]`. `e` and `f` are CSS pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AffineMatrix {
    #[serde(serialize_with = "number")]
    pub a: f64,
    #[serde(serialize_with = "number")]
    pub b: f64,
    #[serde(serialize_with = "number")]
    pub c: f64,
    #[serde(serialize_with = "number")]
    pub d: f64,
    #[serde(serialize_with = "number")]
    pub e: f64,
    #[serde(serialize_with = "number")]
    pub f: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rotate3dOperation {
    pub rotate3d: RotateAxisDegrees,
}

/// A rotation around the direction vector `[x, y, z]`, clockwise when looking along it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RotateAxisDegrees {
    #[serde(serialize_with = "number")]
    pub x: f64,
    #[serde(serialize_with = "number")]
    pub y: f64,
    #[serde(serialize_with = "number")]
    pub z: f64,
    #[serde(serialize_with = "number")]
    pub degrees: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerspectiveOperation {
    pub perspective: PerspectiveDepth,
}

/// The viewer distance of a `perspective()` function. Absent is `none`, the identity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerspectiveDepth {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<Length>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Matrix3dOperation {
    /// The 16 values of CSS `matrix3d()` in written (column-major) order.
    pub matrix3d: Vec<f64>,
}

/// The place of the offset transform in a transform list.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OffsetOperation {
    pub offset: OffsetSlot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OffsetSlot {
    Path,
}

/// One clip shape applied to the painted output of an element. `reference_box` is the box
/// the shape is sized and positioned against; absent means the border box, which is the
/// CSS Masking 1 default and the only reference the legacy clip property uses. The SVG
/// boxes (`fillBox`, `strokeBox`, `viewBox`) exist for inputs that clip in user space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeClip {
    pub shape: ClipShape,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_box: Option<ClipShapeReferenceBox>,
}

/// The element or SVG box a clip shape resolves against.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeReferenceBox {
    MarginBox,
    BorderBox,
    PaddingBox,
    ContentBox,
    FillBox,
    StrokeBox,
    ViewBox,
}

/// One basic clip shape (CSS Shapes 1 §3.1). Percentages resolve against the used
/// dimensions of the reference box; the coordinate origin is its top-left corner.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClipShape {
    Inset(ClipShapeInset),
    Xywh(ClipShapeXywh),
    Rect(ClipShapeRect),
    Circle(ClipShapeCircle),
    Ellipse(ClipShapeEllipse),
    Polygon(ClipShapePolygon),
    Box(ClipShapeBox),
    /// `path()`: an SVG path in reference-box pixels.
    Path(ClipShapePath),
    /// `ray()` (CSS Motion Path 1 §2.1.1): a straight line from a start point. It is only
    /// valid as an offset path.
    Ray(ClipShapeRay),
}

/// The edges of a reference box used directly as the clip shape, including any corner
/// shaping the element's own border radius gives that box (CSS Masking 1 §5.1). The
/// clip entry's reference box is still the sizing reference for the rest of the value;
/// this shape carries the box it outlines because that box is the shape itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeBox {
    #[serde(rename = "box")]
    pub shaped_box: ClipShapeReferenceBox,
}

/// `inset()`: edge insets from the corresponding reference-box edges, with optional
/// rounded corners.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeInset {
    pub inset: ClipShapeInsets,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeInsets {
    pub top: LengthSum,
    pub right: LengthSum,
    pub bottom: LengthSum,
    pub left: LengthSum,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ClipShapeCorners>,
}

/// `xywh()`: offsets from the top and left reference-box edges plus a size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeXywh {
    pub xywh: ClipShapeXywhRect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeXywhRect {
    pub x: LengthSum,
    pub y: LengthSum,
    pub width: LengthSum,
    pub height: LengthSum,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ClipShapeCorners>,
}

/// `rect()`: rectangle edges as offsets from the top edge (top, bottom) or the left edge
/// (right, left) of the reference box. An `auto` edge coincides with the corresponding
/// reference-box edge. The legacy clip property uses the same offsets with lengths only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRect {
    pub rect: ClipShapeRectEdges,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRectEdges {
    pub top: ClipShapeRectEdge,
    pub right: ClipShapeRectEdge,
    pub bottom: ClipShapeRectEdge,
    pub left: ClipShapeRectEdge,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<ClipShapeCorners>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClipShapeRectEdge {
    Auto(ClipShapeRectAuto),
    Length(LengthSum),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeRectAuto {
    Auto,
}

/// Corner radii in border-radius order. Each corner carries a horizontal and a vertical
/// radius; horizontal percentages resolve against the reference-box width and vertical
/// percentages against its height (CSS Backgrounds 3 §4.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCorners {
    pub top_left: ClipShapeCornerRadius,
    pub top_right: ClipShapeCornerRadius,
    pub bottom_right: ClipShapeCornerRadius,
    pub bottom_left: ClipShapeCornerRadius,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCornerRadius {
    pub x: LengthSum,
    pub y: LengthSum,
}

/// `circle()`: radius defaults to `closestSide` and the center to the reference-box
/// center when omitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCircle {
    pub circle: ClipShapeCircleShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCircleShape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<ClipShapeRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<ClipShapeCenter>,
}

/// `ellipse()`: horizontal and vertical radii, defaulting to `closestSide` when omitted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeEllipse {
    pub ellipse: ClipShapeEllipseShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeEllipseShape {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_x: Option<ClipShapeRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_y: Option<ClipShapeRadius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<ClipShapeCenter>,
}

/// A circle or ellipse radius. A length percentage of a circle radius resolves against
/// the scaled diagonal `sqrt(width² + height²)/sqrt(2)` of the reference box; ellipse
/// radii resolve per axis. `closestSide`/`farthestSide` measure from the center to the
/// nearest or farthest reference-box side (CSS Images 4 §3.3 radial-size).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ClipShapeRadius {
    Extent(ClipShapeRadialExtent),
    Length(LengthSum),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeRadialExtent {
    ClosestSide,
    FarthestSide,
}

/// A point inside the reference box. `alignment` is the fraction of the box dimension
/// (0 start, 0.5 centre, 1 end), plus an optional signed length offset; this is the
/// `<position>` value reduced to a point, which has no extent of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCenter {
    pub x: ClipShapeCenterAxis,
    pub y: ClipShapeCenterAxis,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeCenterAxis {
    #[serde(serialize_with = "number")]
    pub alignment: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<LengthSum>,
}

/// `polygon()`: vertices in order, closed back to the first. `fillRule` is nonzero when
/// omitted; `round` is the vertex rounding length (CSS Shapes 1 §3.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePolygon {
    pub polygon: ClipShapePolygonShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePolygonShape {
    pub points: Vec<ClipShapePoint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_rule: Option<ClipShapeFillRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<LengthSum>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePoint {
    pub x: LengthSum,
    pub y: LengthSum,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeFillRule {
    Nonzero,
    Evenodd,
}

/// `path()` (CSS Shapes 1 §3.1): SVG 2 path data, normalized to absolute move, line,
/// cubic, quadratic, elliptical arc and close commands. Coordinates are pixels from the
/// top-left corner of the reference box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePath {
    pub path: ClipShapePathShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapePathShape {
    pub segments: Vec<PathSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_rule: Option<ClipShapeFillRule>,
}

/// One absolute SVG 2 path command (SVG 2 §9.3). Horizontal and vertical lines are lines,
/// and smooth curves carry their reflected control point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum PathSegment {
    Move {
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Line {
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Cubic {
        #[serde(serialize_with = "number")]
        x1: f64,
        #[serde(serialize_with = "number")]
        y1: f64,
        #[serde(serialize_with = "number")]
        x2: f64,
        #[serde(serialize_with = "number")]
        y2: f64,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Quadratic {
        #[serde(serialize_with = "number")]
        x1: f64,
        #[serde(serialize_with = "number")]
        y1: f64,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    /// An elliptical arc with SVG 2 §9.3.8 endpoint parameters; `rotation` is in degrees.
    Arc {
        #[serde(serialize_with = "number")]
        rx: f64,
        #[serde(serialize_with = "number")]
        ry: f64,
        #[serde(serialize_with = "number")]
        rotation: f64,
        large_arc: bool,
        sweep: bool,
        #[serde(serialize_with = "number")]
        x: f64,
        #[serde(serialize_with = "number")]
        y: f64,
    },
    Close,
}

/// The named numbers of one path command, for checks that every one is finite.
pub fn path_segment_numbers(segment: &PathSegment) -> Vec<(&'static str, f64)> {
    match *segment {
        PathSegment::Move { x, y } | PathSegment::Line { x, y } => vec![("x", x), ("y", y)],
        PathSegment::Cubic {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => vec![
            ("x1", x1),
            ("y1", y1),
            ("x2", x2),
            ("y2", y2),
            ("x", x),
            ("y", y),
        ],
        PathSegment::Quadratic { x1, y1, x, y } => {
            vec![("x1", x1), ("y1", y1), ("x", x), ("y", y)]
        }
        PathSegment::Arc {
            rx,
            ry,
            rotation,
            x,
            y,
            ..
        } => vec![
            ("rx", rx),
            ("ry", ry),
            ("rotation", rotation),
            ("x", x),
            ("y", y),
        ],
        PathSegment::Close => Vec::new(),
    }
}

/// `ray()` (CSS Motion Path 1 §2.1.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRay {
    pub ray: ClipShapeRayShape,
}

/// `angle` is a bearing in degrees: 0 points up and positive turns clockwise. `size` is
/// the path length, `closestSide` when omitted. `contain` shortens the path so the box
/// stays inside. `center` is the start point in the containing block; when omitted the
/// start is the element's offset position, or the center when it has none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeRayShape {
    #[serde(serialize_with = "number")]
    pub angle: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ClipShapeRaySize>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub contain: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub center: Option<ClipShapeCenter>,
}

/// The length of a ray: the distance from its start to the closest or farthest side or
/// corner of the reference box, or to where it leaves the box (`sides`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClipShapeRaySize {
    ClosestSide,
    ClosestCorner,
    FarthestSide,
    FarthestCorner,
    Sides,
}

/// One background fill layer. Geometry fields are optional because they are meaningful
/// for image and gradient tiles but usually meaningless for a solid fill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillLayer {
    pub paint: FillPaint,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<FillSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<FillPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<FillRepeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<FillBox>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<FillBox>,
    /// Mask layers only: which channel of the image is the coverage. Absent means the image
    /// kind decides (`matchSource`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<MaskMode>,
    /// Mask layers only: how this layer combines with the layers below it. Absent means `add`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composite: Option<MaskComposite>,
    /// Fill layers only: how this layer mixes with the layers and the color below it inside
    /// the element's own background. Absent means `normal`.
    #[serde(default, rename = "blendMode", skip_serializing_if = "Option::is_none")]
    pub blend_mode: Option<FillBlendMode>,
}

/// CSS Masking 1 mask-mode: the channel of a mask image that becomes its coverage.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskMode {
    Alpha,
    Luminance,
    /// Alpha for images and gradients; the referenced element's own mask channel for an
    /// SVG mask element.
    MatchSource,
}

/// CSS Masking 1 mask-composite, as the Porter-Duff operator of this layer (source) over the
/// layers below it (destination).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MaskComposite {
    Add,
    Subtract,
    Intersect,
    Exclude,
}

/// CSS Compositing 1 separable and non-separable blend modes for background layers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillBlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

/// One Filter Effects 1 filter function. Amounts are the computed values: a fraction where
/// the function takes a percentage, degrees for a hue rotation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FilterOperation {
    Brightness {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Contrast {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Grayscale {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    HueRotate {
        #[serde(serialize_with = "number")]
        degrees: f64,
    },
    Invert {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Opacity {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Saturate {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    Sepia {
        #[serde(serialize_with = "number")]
        amount: f64,
    },
    /// A Gaussian blur whose standard deviation is `radius`.
    Blur { radius: LengthSum },
    /// A blurred, offset copy of the alpha channel in `color` drawn below the input. An
    /// absent color is the element's text color.
    DropShadow {
        x: LengthSum,
        y: LengthSum,
        blur: LengthSum,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillPaint {
    /// A uniform colour over the layer's clip area.
    Solid { color: String },
    /// A linear colour interpolation. `angle` is degrees clockwise from upward.
    LinearGradient {
        #[serde(serialize_with = "number")]
        angle: f64,
        /// The line points at this corner and its angle follows the tile's aspect ratio, so
        /// the halfway colour crosses the two neighbouring corners. `angle` then holds the
        /// value for a square tile.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        corner: Option<FillCorner>,
        stops: Vec<FillColorStop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeating: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// A radial colour interpolation around `center`.
    RadialGradient {
        shape: FillRadialShape,
        extent: FillRadialExtent,
        /// Explicit radii. When present they replace `extent`; percentages are proportional
        /// to the tile's width and height.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        radius: Option<FillRadius>,
        center: FillPosition,
        stops: Vec<FillColorStop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeating: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// A conic colour interpolation around `center`, starting at `from_angle` degrees
    /// clockwise from upward.
    ConicGradient {
        #[serde(rename = "fromAngle", alias = "from_angle", serialize_with = "number")]
        from_angle: f64,
        center: FillPosition,
        stops: Vec<FillColorStop>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeating: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        interpolation: Option<FillInterpolation>,
    },
    /// An image resource. Project assets remain source references; materialized archive
    /// bytes use the content-addressed `asset` form.
    Image { reference: FillImageReference },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillRadius {
    pub x: LengthSum,
    pub y: LengthSum,
}

/// The colour space a gradient blends its stops in. Absent means gamma-encoded sRGB.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillInterpolation {
    pub space: FillColorSpace,
    /// The way around the hue circle, for spaces with a hue. Absent means the shorter arc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<FillHueDirection>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillColorSpace {
    Srgb,
    /// Linear light. Blending in CIE XYZ gives the same colours.
    SrgbLinear,
    DisplayP3,
    A98Rgb,
    ProphotoRgb,
    Rec2020,
    Lab,
    Oklab,
    Lch,
    Oklch,
    Hsl,
    Hwb,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillHueDirection {
    Shorter,
    Longer,
    Increasing,
    Decreasing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRadialShape {
    Circle,
    Ellipse,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRadialExtent {
    ClosestSide,
    FarthestSide,
    ClosestCorner,
    FarthestCorner,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillImageReference {
    /// A project-relative asset path. Readers that cannot access project bytes keep it unrendered.
    Project { path: String },
    /// A content-addressed archive asset `asset-<sha256>.<extension>`.
    Asset {
        asset: String,
        sha256: String,
        bytes: u64,
    },
    /// A remote URL declared by source. Archive rendering must not fetch it.
    External { url: String },
}

/// One colour stop. Positions are lengths along the gradient line; percentages are
/// proportional to that line. Missing positions participate in even distribution.
/// Along a conic gradient, 100% is one full turn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillColorStop {
    /// Lowercase sRGB hex, `#rrggbb` or `#rrggbbaa`.
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<LengthSum>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<LengthSum>,
    /// Where the halfway colour between this stop and the next one falls. Absent means the
    /// middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<LengthSum>,
}

/// The tile size of one fill layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum FillSize {
    /// Use the paint's intrinsic size when it has one.
    Auto,
    /// Scale proportionally until the paint covers the positioning area.
    Cover,
    /// Scale proportionally until the whole paint fits inside the positioning area.
    Contain,
    /// Explicit axis sizes; an absent axis keeps intrinsic or proportional sizing.
    Explicit {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width: Option<LengthSum>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height: Option<LengthSum>,
    },
}

/// A position inside the positioning area. `alignment` is the fraction of leftover free
/// space placed before the paint (0 start, 0.5 centre, 1 end), plus an optional offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillPosition {
    pub x: FillAxisPosition,
    pub y: FillAxisPosition,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillAxisPosition {
    #[serde(serialize_with = "number")]
    pub alignment: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<LengthSum>,
}

/// How one fill layer tiles on each axis.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FillRepeat {
    pub x: FillRepeatMode,
    pub y: FillRepeatMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillRepeatMode {
    Repeat,
    NoRepeat,
    Space,
    Round,
}

/// The element box used for positioning/origin or clipping.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FillBox {
    BorderBox,
    PaddingBox,
    ContentBox,
    /// Mask layers only: the layer is not clipped to a box.
    NoClip,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LengthUnit {
    Vw,
    Vh,
    Svw,
    Svh,
    Lvw,
    Lvh,
    Dvw,
    Dvh,
    Vmin,
    Vmax,
    Cqw,
    Cqh,
    Cqi,
    Cqb,
    Cqmin,
    Cqmax,
    Px,
    Rem,
    Em,
    Ch,
    Ex,
    Cap,
    Ic,
    Lh,
    Rlh,
    /// Root-relative font units (CSS Values 4 §6.1.2): the root element's x-height,
    /// `0` advance, cap height and `水` advance.
    Rex,
    Rch,
    Rcap,
    Ric,
    Percent,
    Pt,
    Dp,
    Sp,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Length {
    #[serde(serialize_with = "number")]
    pub value: f64,
    pub unit: LengthUnit,
}

/// One shadow of the text mask. Offsets are signed and the blur radius
/// is twice the Gaussian standard deviation. Absent color means current ink.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TextShadowLayer {
    pub x: LengthSum,
    pub y: LengthSum,
    pub blur: LengthSum,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

pub const MAX_TEXT_SHADOWS: usize = 32;

/// One node in a typed length calculation tree (CSS Values and Units 4 §10.10).
/// Leaf dimensions keep their source unit so layout can resolve viewport,
/// font-relative, container-query and percentage bases with element-specific
/// evidence. `Number` leaves are the unitless operands required by products
/// and inversions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum LengthExpressionNode {
    Dimension {
        #[serde(serialize_with = "number")]
        value: f64,
        unit: LengthUnit,
    },
    Number {
        #[serde(serialize_with = "number")]
        value: f64,
    },
    Sum {
        terms: Vec<LengthExpressionNode>,
    },
    Negate {
        value: Box<LengthExpressionNode>,
    },
    Product {
        factors: Vec<LengthExpressionNode>,
    },
    Invert {
        value: Box<LengthExpressionNode>,
    },
    Min {
        values: Vec<LengthExpressionNode>,
    },
    Max {
        values: Vec<LengthExpressionNode>,
    },
    Clamp {
        min: Box<LengthExpressionNode>,
        preferred: Box<LengthExpressionNode>,
        max: Box<LengthExpressionNode>,
    },
    /// CSS Anchor Positioning 1 §3.2 `anchor()` and §4.1 `anchor-size()`: an edge position or a
    /// size of an anchor box, known only after in-flow layout.
    Anchor {
        /// `true` for `anchor-size()`.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        size: bool,
        /// The anchor name; absent is the default anchor of `placementAnchor`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// For `anchor()`: `top`, `right`, `bottom`, `left`, `center`, `start`, `end`,
        /// `self-start`, `self-end`, `inside`, `outside`, or a percentage such as `50%`. For
        /// `anchor-size()`: `width`, `height`, `block`, `inline`, `self-block`, `self-inline`,
        /// or empty for the axis of the property.
        side: String,
        /// The value used when no acceptable anchor exists.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fallback: Option<Box<LengthExpressionNode>>,
    },
}

impl LengthExpressionNode {
    /// Calls `visit` with the value and unit of every dimension leaf in depth-first order.
    pub fn dimensions(&self, visit: &mut impl FnMut(f64, LengthUnit)) {
        match self {
            Self::Dimension { value, unit } => visit(*value, *unit),
            Self::Number { .. } => {}
            Self::Sum { terms } => {
                for term in terms {
                    term.dimensions(visit);
                }
            }
            Self::Negate { value } | Self::Invert { value } => value.dimensions(visit),
            Self::Product { factors } => {
                for factor in factors {
                    factor.dimensions(visit);
                }
            }
            Self::Min { values } | Self::Max { values } => {
                for value in values {
                    value.dimensions(visit);
                }
            }
            Self::Clamp {
                min,
                preferred,
                max,
            } => {
                min.dimensions(visit);
                preferred.dimensions(visit);
                max.dimensions(visit);
            }
            Self::Anchor { fallback, .. } => {
                if let Some(fallback) = fallback {
                    fallback.dimensions(visit);
                }
            }
        }
    }

    /// Visit the anchor name of each `anchor()` and `anchor-size()` the calculation reads,
    /// `None` for the default anchor. A fallback is read only when its function finds no
    /// anchor, so its anchors are not visited.
    pub fn anchor_names<'a>(&'a self, visit: &mut impl FnMut(Option<&'a str>)) {
        match self {
            Self::Anchor { name, .. } => visit(name.as_deref()),
            Self::Dimension { .. } | Self::Number { .. } => {}
            Self::Sum { terms: values }
            | Self::Product { factors: values }
            | Self::Min { values }
            | Self::Max { values } => {
                for value in values {
                    value.anchor_names(visit);
                }
            }
            Self::Negate { value } | Self::Invert { value } => value.anchor_names(visit),
            Self::Clamp {
                min,
                preferred,
                max,
            } => {
                min.anchor_names(visit);
                preferred.anchor_names(visit);
                max.anchor_names(visit);
            }
        }
    }

    /// Whether the calculation reads an anchor box.
    pub fn contains_anchor(&self) -> bool {
        match self {
            Self::Anchor { .. } => true,
            Self::Dimension { .. } | Self::Number { .. } => false,
            Self::Sum { terms: values }
            | Self::Product { factors: values }
            | Self::Min { values }
            | Self::Max { values } => values.iter().any(Self::contains_anchor),
            Self::Negate { value } | Self::Invert { value } => value.contains_anchor(),
            Self::Clamp {
                min,
                preferred,
                max,
            } => min.contains_anchor() || preferred.contains_anchor() || max.contains_anchor(),
        }
    }

    pub fn contains_percentage(&self) -> bool {
        let mut found = false;
        self.dimensions(&mut |_, unit| {
            found |= unit == LengthUnit::Percent;
        });
        found
    }
}

/// Whether `side` names an edge of `anchor()` (CSS Anchor Positioning 1 §3.2) or a size of
/// `anchor-size()` (§4.1).
pub fn anchor_side_valid(size: bool, side: &str) -> bool {
    if size {
        return matches!(
            side,
            "" | "width" | "height" | "block" | "inline" | "self-block" | "self-inline"
        );
    }
    matches!(
        side,
        "top"
            | "right"
            | "bottom"
            | "left"
            | "center"
            | "start"
            | "end"
            | "self-start"
            | "self-end"
            | "inside"
            | "outside"
    ) || side
        .strip_suffix('%')
        .and_then(|number| number.parse::<f64>().ok())
        .is_some_and(f64::is_finite)
}

/// An additive schema-v1 feature a reader may or may not support. Base v1 documents use
/// none of these features; existing strict readers reject documents that carry them.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReaderFeature {
    StyleProperty(StyleProperty),
    SpLength,
    FontRelativeLength,
    ContainerQueryLength,
    TracksValue,
    GridAreasValue,
    GridLineValue,
    TransformsValue,
    LayerNode,
    ElementRole,
    Motion,
    Animation,
    BuiltCssCascade,
    PlaceholderSubject,
    ElementPropSources,
    SubstitutedStyleValue,
    UnresolvedStyleProperty,
    LocalProgram,
    ExpansionEnvironment,
    ScreenLayoutChain,
    FontSizeEvidence,
    RedirectEdge,
    JustifyContentStretch,
    FlexWrapReverse,
    FlexWrapBalance,
    LengthExpressionValue,
    ListMarker,
    GeneratedBoxes,
    ShadowRoot,
    DocumentAncestry,
    Drawing,
    /// `anchor()` and `anchor-size()` nodes in length expressions.
    AnchorFunction,
    /// A [`LengthSum`] of several units.
    LengthSum,
    PlatformControl,
    Symbol,
    /// `Element.particles`.
    Particles,
}

/// Reader-declared support for additive schema-v1 features.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReaderCapabilities {
    features: BTreeSet<ReaderFeature>,
}

impl ReaderCapabilities {
    /// The strict base-v1 feature set: none of the additive features.
    pub fn base() -> Self {
        Self::default()
    }

    /// Every additive feature known to this crate.
    pub fn current() -> Self {
        let mut capabilities = Self::base();
        for feature in [
            ReaderFeature::StyleProperty(StyleProperty::OverflowY),
            ReaderFeature::StyleProperty(StyleProperty::WritingDirection),
            ReaderFeature::StyleProperty(StyleProperty::BoxSizing),
            ReaderFeature::StyleProperty(StyleProperty::GridTemplateColumns),
            ReaderFeature::StyleProperty(StyleProperty::GridTemplateAreas),
            ReaderFeature::StyleProperty(StyleProperty::GridAutoFlow),
            ReaderFeature::StyleProperty(StyleProperty::GridAutoColumns),
            ReaderFeature::StyleProperty(StyleProperty::GridAutoRows),
            ReaderFeature::StyleProperty(StyleProperty::GridTemplateRows),
            ReaderFeature::StyleProperty(StyleProperty::GridColumnStart),
            ReaderFeature::StyleProperty(StyleProperty::GridColumnEnd),
            ReaderFeature::StyleProperty(StyleProperty::GridColumnSpan),
            ReaderFeature::StyleProperty(StyleProperty::GridRowStart),
            ReaderFeature::StyleProperty(StyleProperty::GridRowEnd),
            ReaderFeature::StyleProperty(StyleProperty::GridRowSpan),
            ReaderFeature::StyleProperty(StyleProperty::Transform),
            ReaderFeature::StyleProperty(StyleProperty::TransformOriginX),
            ReaderFeature::StyleProperty(StyleProperty::TransformOriginY),
            ReaderFeature::StyleProperty(StyleProperty::Isolation),
            ReaderFeature::StyleProperty(StyleProperty::FontOpticalSize),
            ReaderFeature::StyleProperty(StyleProperty::LineSpacing),
            ReaderFeature::StyleProperty(StyleProperty::ColorScheme),
            ReaderFeature::StyleProperty(StyleProperty::JustifyItems),
            ReaderFeature::StyleProperty(StyleProperty::JustifySelf),
            ReaderFeature::StyleProperty(StyleProperty::AlignSelf),
            ReaderFeature::StyleProperty(StyleProperty::AlignContent),
            ReaderFeature::StyleProperty(StyleProperty::FillLayers),
            ReaderFeature::StyleProperty(StyleProperty::MaskLayers),
            ReaderFeature::StyleProperty(StyleProperty::Filter),
            ReaderFeature::StyleProperty(StyleProperty::BackgroundClip),
            ReaderFeature::StyleProperty(StyleProperty::Visibility),
            ReaderFeature::StyleProperty(StyleProperty::TabSize),
            ReaderFeature::StyleProperty(StyleProperty::CaptionSide),
            ReaderFeature::StyleProperty(StyleProperty::WordBreak),
            ReaderFeature::StyleProperty(StyleProperty::OverflowWrap),
            ReaderFeature::StyleProperty(StyleProperty::ColumnCount),
            ReaderFeature::StyleProperty(StyleProperty::ColumnWidth),
            ReaderFeature::StyleProperty(StyleProperty::ColumnFill),
            ReaderFeature::StyleProperty(StyleProperty::ColumnSpan),
            ReaderFeature::StyleProperty(StyleProperty::BreakInside),
            ReaderFeature::StyleProperty(StyleProperty::Float),
            ReaderFeature::StyleProperty(StyleProperty::Clear),
            ReaderFeature::StyleProperty(StyleProperty::ContainerType),
            ReaderFeature::StyleProperty(StyleProperty::MaxLines),
            ReaderFeature::StyleProperty(StyleProperty::BlockEllipsis),
            ReaderFeature::StyleProperty(StyleProperty::TextIndent),
            ReaderFeature::StyleProperty(StyleProperty::TextShadow),
            ReaderFeature::StyleProperty(StyleProperty::LineBreakStrategy),
            ReaderFeature::StyleProperty(StyleProperty::FieldSizing),
            ReaderFeature::StyleProperty(StyleProperty::Zoom),
            ReaderFeature::StyleProperty(StyleProperty::ClipShape),
            ReaderFeature::StyleProperty(StyleProperty::ScrollbarWidth),
            ReaderFeature::StyleProperty(StyleProperty::ScrollbarColor),
            ReaderFeature::StyleProperty(StyleProperty::ScrollbarGutter),
            ReaderFeature::StyleProperty(StyleProperty::FontFeatures),
            ReaderFeature::StyleProperty(StyleProperty::FontVariationAxes),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationColor),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationStyle),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationThickness),
            ReaderFeature::StyleProperty(StyleProperty::TextUnderlineOffset),
            ReaderFeature::StyleProperty(StyleProperty::TextUnderlinePosition),
            ReaderFeature::StyleProperty(StyleProperty::TextDecorationSkipInk),
            ReaderFeature::StyleProperty(StyleProperty::FillPaint),
            ReaderFeature::StyleProperty(StyleProperty::FillOpacity),
            ReaderFeature::StyleProperty(StyleProperty::StrokePaint),
            ReaderFeature::StyleProperty(StyleProperty::StrokeWidth),
            ReaderFeature::StyleProperty(StyleProperty::StrokeLineCap),
            ReaderFeature::StyleProperty(StyleProperty::StrokeLineJoin),
            ReaderFeature::StyleProperty(StyleProperty::StrokeMiterlimit),
            ReaderFeature::StyleProperty(StyleProperty::StrokeDashArray),
            ReaderFeature::StyleProperty(StyleProperty::StrokeDashOffset),
            ReaderFeature::StyleProperty(StyleProperty::StrokeOpacity),
            ReaderFeature::StyleProperty(StyleProperty::TableLayout),
            ReaderFeature::StyleProperty(StyleProperty::BorderSpacing),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentFit),
            ReaderFeature::StyleProperty(StyleProperty::ReplacedContentPosition),
            ReaderFeature::StyleProperty(StyleProperty::OutlineColor),
            ReaderFeature::StyleProperty(StyleProperty::OutlineStyle),
            ReaderFeature::StyleProperty(StyleProperty::OutlineWidth),
            ReaderFeature::StyleProperty(StyleProperty::OutlineOffset),
            ReaderFeature::StyleProperty(StyleProperty::BorderImage),
            ReaderFeature::StyleProperty(StyleProperty::MaskBorder),
            ReaderFeature::StyleProperty(StyleProperty::Reflection),
            ReaderFeature::StyleProperty(StyleProperty::OffsetPath),
            ReaderFeature::StyleProperty(StyleProperty::WrapShape),
            ReaderFeature::StyleProperty(StyleProperty::ImageCrop),
            ReaderFeature::StyleProperty(StyleProperty::ImageSlice),
            ReaderFeature::StyleProperty(StyleProperty::ForegroundLayers),
            ReaderFeature::StyleProperty(StyleProperty::BoxShape),
            ReaderFeature::SpLength,
            ReaderFeature::FontRelativeLength,
            ReaderFeature::ContainerQueryLength,
            ReaderFeature::TracksValue,
            ReaderFeature::GridAreasValue,
            ReaderFeature::GridLineValue,
            ReaderFeature::TransformsValue,
            ReaderFeature::LayerNode,
            ReaderFeature::ElementRole,
            ReaderFeature::Motion,
            ReaderFeature::Animation,
            ReaderFeature::BuiltCssCascade,
            ReaderFeature::PlaceholderSubject,
            ReaderFeature::ElementPropSources,
            ReaderFeature::SubstitutedStyleValue,
            ReaderFeature::UnresolvedStyleProperty,
            ReaderFeature::LocalProgram,
            ReaderFeature::ExpansionEnvironment,
            ReaderFeature::ScreenLayoutChain,
            ReaderFeature::FontSizeEvidence,
            ReaderFeature::RedirectEdge,
            ReaderFeature::JustifyContentStretch,
            ReaderFeature::FlexWrapReverse,
            ReaderFeature::FlexWrapBalance,
            ReaderFeature::LengthExpressionValue,
            ReaderFeature::ListMarker,
            ReaderFeature::GeneratedBoxes,
            ReaderFeature::ShadowRoot,
            ReaderFeature::DocumentAncestry,
            ReaderFeature::Drawing,
            ReaderFeature::AnchorFunction,
            ReaderFeature::LengthSum,
            ReaderFeature::PlatformControl,
            ReaderFeature::Symbol,
            ReaderFeature::Particles,
        ] {
            capabilities.features.insert(feature);
        }
        for style in SIMPLE_STYLES {
            capabilities
                .features
                .insert(ReaderFeature::StyleProperty(style.property));
        }
        capabilities
    }

    /// Returns this set with one additional declared feature.
    pub fn with_feature(mut self, feature: ReaderFeature) -> Self {
        self.features.insert(feature);
        self
    }

    pub fn supports(&self, feature: ReaderFeature) -> bool {
        self.features.contains(&feature)
    }
}

/// When a declaration applies. All present fields must hold.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Condition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<Expr>,
    /// When present, `expr` must resolve to exactly this JSON value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals: Option<Value>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Interaction {
    Hover,
    Focus,
    Pressed,
    Disabled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorScheme {
    Light,
    Dark,
}

/// A declared motion item. `from` and `to` are endpoints of one style property; playback
/// supplies clocks, gesture samples and scroll progress.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Motion {
    pub id: String,
    /// Existing node whose property changes.
    pub target: String,
    pub property: StyleProperty,
    pub trigger: MotionTrigger,
    pub from: StyleValue,
    pub to: StyleValue,
    #[serde(serialize_with = "number")]
    pub duration_ms: f64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub delay_ms: Option<f64>,
    pub easing: MotionEasing,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_number"
    )]
    pub iterations: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reduced_motion: Option<ReducedMotion>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum MotionTrigger {
    State { condition: Condition },
    Presence { phase: PresencePhase },
    Gesture,
    Scroll,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresencePhase {
    Enter,
    Exit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum MotionEasing {
    #[serde(rename = "linear")]
    Linear,
    #[serde(rename = "ease")]
    Ease,
    #[serde(rename = "ease-in")]
    EaseIn,
    #[serde(rename = "ease-out")]
    EaseOut,
    #[serde(rename = "ease-in-out")]
    EaseInOut,
    #[serde(rename = "cubicBezier")]
    CubicBezier { points: [f64; 4] },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ReducedMotion {
    None,
    Replacement { value: StyleValue },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemSchema {
    pub id: String,
    pub name: String,
    pub fields: Vec<Field>,
    pub origin: Origin,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeRef,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
}

/// A named design token. The name is kept as written so it can become a design variable.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub group: TokenGroup,
    pub value: StyleValue,
    /// Values per mode, such as `dark`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modes: BTreeMap<String, StyleValue>,
    pub syntax: StyleSyntax,
    /// Where a project defines the token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Package that defines the token, for framework defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TokenGroup {
    Color,
    Spacing,
    Typography,
    Radius,
    Size,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    pub id: String,
    /// The node that triggers the navigation.
    pub from: String,
    pub kind: EdgeKind,
    pub to: EdgeTarget,
    pub origin: Origin,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgeKind {
    /// A declarative link (`<Link>`, `NavigationLink`).
    Link,
    /// An imperative navigation call.
    Navigate,
    /// A sheet, dialog or other presentation over the current screen.
    Present,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum EdgeTarget {
    Screen {
        screen: String,
    },
    /// A route path that matches no screen in the model.
    Route {
        route: String,
    },
    Opaque {
        expr: Expr,
    },
}

/// A route that the router configuration declares as a redirect (`from` → `to`). `from` is
/// a concrete route path, not a node: a redirect route renders nothing of its own. Only a
/// declaration read from compiler-resolved route objects, build artifacts or executed route
/// configuration may produce one; undeclared navigations (guards, imperative calls) never do.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RedirectEdge {
    /// `redirect:<from>`.
    pub id: String,
    /// The concrete route path the declaration redirects.
    pub from: String,
    pub to: RedirectTarget,
    pub origin: Origin,
    /// What declared the redirect, for example the route record field named by a stack
    /// rule and the evidence it was read from.
    pub evidence: String,
    pub location: Location,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum RedirectTarget {
    /// A concrete declared target route.
    Route { route: String },
    /// The declaration exists but its target is computed at run time or otherwise unknown.
    Unresolved { reason: String },
}

/// The outcome of following declared redirects from one requested route.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RedirectResolution {
    /// The route is not the source of a declared redirect.
    NotRedirect,
    /// Following the declared chain reaches the concrete route of a screen.
    Screen {
        /// Every route visited, starting with the requested one and ending at the target.
        chain: Vec<String>,
        screen: String,
    },
    /// The chain is declared but its end is unknown; `reason` says why.
    Unknown { chain: Vec<String>, reason: String },
}

impl RedirectResolution {
    pub fn target_route(&self) -> Option<&str> {
        match self {
            Self::Screen { chain, .. } => chain.last().map(String::as_str),
            Self::NotRedirect | Self::Unknown { .. } => None,
        }
    }
}

/// Removes a trailing slash (except for the root) so `/a/` and `/a` name one route.
pub fn normalize_route(route: &str) -> &str {
    if route.len() > 1 {
        route.trim_end_matches('/')
    } else {
        route
    }
}

/// Follows declared redirect edges from `route`. Pure: the same model and route always give
/// the same result. A target that is runtime-computed, not a concrete screen route, or part
/// of a cycle stays unknown with a reason; nothing is guessed.
pub fn resolve_redirect(model: &SourceModel, route: &str) -> RedirectResolution {
    let find = |route: &str| {
        let route = normalize_route(route);
        model
            .redirect_edges
            .iter()
            .find(|edge| normalize_route(&edge.from) == route)
    };
    let Some(mut edge) = find(route) else {
        return RedirectResolution::NotRedirect;
    };
    let mut chain = vec![normalize_route(route).to_owned()];
    loop {
        let target = match &edge.to {
            RedirectTarget::Route { route } => normalize_route(route).to_owned(),
            RedirectTarget::Unresolved { reason } => {
                return RedirectResolution::Unknown {
                    chain,
                    reason: format!("redirect target of {} is unresolved: {reason}", edge.from),
                };
            }
        };
        if chain.contains(&target) {
            chain.push(target);
            return RedirectResolution::Unknown {
                reason: format!("declared redirects form a cycle: {}", chain.join(" → ")),
                chain,
            };
        }
        chain.push(target.clone());
        if let Some(next) = find(&target) {
            edge = next;
            continue;
        }
        let screens: Vec<&Screen> = model
            .screens
            .iter()
            .filter(|screen| {
                screen
                    .route
                    .as_deref()
                    .is_some_and(|candidate| normalize_route(candidate) == target)
            })
            .collect();
        return match screens.as_slice() {
            [screen] => RedirectResolution::Screen {
                chain,
                screen: screen.id.clone(),
            },
            [] => RedirectResolution::Unknown {
                reason: format!("redirect target {target} is not a concrete screen route"),
                chain,
            },
            _ => RedirectResolution::Unknown {
                reason: format!("redirect target {target} names more than one screen"),
                chain,
            },
        };
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}

/// Writes whole numbers without a fraction (`600`, not `600.0`) so the canonical text
/// matches what other JSON writers produce.
fn optional_number<S: serde::Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(value) => number(value, serializer),
        None => serializer.serialize_none(),
    }
}

fn number<S: serde::Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    const EXACT: f64 = 9_007_199_254_740_992.0;
    if value.fract() == 0.0 && value.abs() < EXACT {
        // Exact: the value is whole and within the range where f64 holds every integer.
        #[allow(clippy::cast_possible_truncation)]
        serializer.serialize_i64(*value as i64)
    } else {
        serializer.serialize_f64(*value)
    }
}

impl SourceModel {
    /// Build a working model for a replacement tree without copying the source
    /// component library. Keep cross-screen evidence for expansion. The caller
    /// must scope references to the selected component before serialization.
    pub fn with_component_root(&self, selected: &Component, root: Node) -> Self {
        let component = Component {
            id: selected.id.clone(),
            name: selected.name.clone(),
            location: selected.location.clone(),
            slots: selected.slots.clone(),
            root,
        };
        Self {
            schema_version: self.schema_version,
            extractor: self.extractor.clone(),
            files: self.files.clone(),
            screens: self.screens.clone(),
            components: vec![component],
            document_style: self.document_style.clone(),
            document_ancestry: self.document_ancestry.clone(),
            built_css_cascade: self.built_css_cascade.clone(),
            motion: self.motion.clone(),
            animations: self.animations.clone(),
            item_schemas: self.item_schemas.clone(),
            session_reads: self.session_reads.clone(),
            session_writes: self.session_writes.clone(),
            fetch_reads: self.fetch_reads.clone(),
            tokens: self.tokens.clone(),
            edges: self.edges.clone(),
            redirect_edges: self.redirect_edges.clone(),
            diagnostics: self.diagnostics.clone(),
            mock_values: self.mock_values.clone(),
            viewport_values: self.viewport_values.clone(),
            environment: self.environment.clone(),
            executed_document: self.executed_document.clone(),
        }
    }

    /// Parses and validates a model document for a reader that supports every v1 addition
    /// known to this crate.
    pub fn from_json(text: &str) -> Result<Self, Vec<ModelError>> {
        Self::from_json_with_capabilities(text, &ReaderCapabilities::current())
    }

    /// Parses and validates a model document, then rejects additive v1 features the reader
    /// did not declare. Readers built before an addition already reject it through strict
    /// deserialization; this negotiation gives newer readers the same explicit boundary.
    pub fn from_json_with_capabilities(
        text: &str,
        capabilities: &ReaderCapabilities,
    ) -> Result<Self, Vec<ModelError>> {
        let model: Self = serde_json::from_str(text).map_err(|error| {
            vec![ModelError {
                pointer: String::new(),
                message: error.to_string(),
            }]
        })?;
        validate(&model)?;
        model.validate_reader_capabilities(capabilities)?;
        Ok(model)
    }

    /// Additive v1 features this document uses.
    pub fn required_features(&self) -> BTreeSet<ReaderFeature> {
        validate::required_features(self)
    }

    /// Checks whether this reader declared every additive feature used by the document.
    pub fn validate_reader_capabilities(
        &self,
        capabilities: &ReaderCapabilities,
    ) -> Result<(), Vec<ModelError>> {
        validate::validate_reader_capabilities(self, capabilities)
    }

    /// Canonical JSON text: two-space indentation and a trailing newline.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self).map(|text| text + "\n")
    }

    pub fn component(&self, id: &str) -> Option<&Component> {
        self.components
            .binary_search_by(|component| component.id.as_str().cmp(id))
            .ok()
            .and_then(|index| self.components.get(index))
    }

    /// Screen-to-screen relations: for each screen, the edges whose trigger node is drawn
    /// on it, following component instances and enclosing `layout_chain` components.
    /// Pairs are sorted and unique.
    pub fn screen_edges(&self) -> Vec<ScreenEdge> {
        let mut out = BTreeSet::new();
        for screen in &self.screens {
            let mut nodes = BTreeSet::new();
            let mut seen = BTreeSet::new();
            self.collect_nodes(&screen.component, &mut seen, &mut nodes);
            for layout in &screen.layout_chain {
                self.collect_nodes(layout, &mut seen, &mut nodes);
            }
            for edge in &self.edges {
                if nodes.contains(edge.from.as_str()) {
                    out.insert(ScreenEdge {
                        from: screen.id.clone(),
                        edge: edge.id.clone(),
                    });
                }
            }
        }
        out.into_iter().collect()
    }

    fn collect_nodes<'a>(
        &'a self,
        component: &'a str,
        seen: &mut BTreeSet<&'a str>,
        nodes: &mut BTreeSet<&'a str>,
    ) {
        if !seen.insert(component) {
            return;
        }
        let Some(component) = self.component(component) else {
            return;
        };
        let mut stack = vec![&component.root];
        while let Some(node) = stack.pop() {
            nodes.insert(node.id());
            if let Node::Instance(instance) = node {
                self.collect_nodes(&instance.component, seen, nodes);
            }
            stack.extend(node.children());
        }
    }
}

/// An edge that starts on a screen. A shared component's edge starts on every screen
/// that draws it.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenEdge {
    pub from: String,
    pub edge: String,
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Self::Fragment(node) => &node.id,
            Self::Element(node) => &node.id,
            Self::Layer(node) => &node.id,
            Self::Instance(node) => &node.id,
            Self::Text(node) => &node.id,
            Self::Branch(node) => &node.id,
            Self::List(node) => &node.id,
            Self::Outlet(node) => &node.id,
            Self::RenderFunction(node) => &node.id,
            Self::Invoke(node) => &node.id,
            Self::CreateElement(node) => &node.id,
            Self::Placeholder(node) => &node.id,
        }
    }

    pub fn location(&self) -> &Location {
        match self {
            Self::Fragment(node) => &node.location,
            Self::Element(node) => &node.location,
            Self::Layer(node) => &node.location,
            Self::Instance(node) => &node.location,
            Self::Text(node) => &node.location,
            Self::Branch(node) => &node.location,
            Self::List(node) => &node.location,
            Self::Outlet(node) => &node.location,
            Self::RenderFunction(node) => &node.location,
            Self::Invoke(node) => &node.location,
            Self::CreateElement(node) => &node.location,
            Self::Placeholder(node) => &node.location,
        }
    }

    /// Direct child nodes, including every branch arm.
    pub fn children(&self) -> Vec<&Node> {
        match self {
            Self::Fragment(node) => node.children.iter().collect(),
            Self::Element(node) => node.children.iter().collect(),
            Self::Layer(node) => node.children.iter().collect(),
            Self::Instance(node) => node.children.iter().collect(),
            Self::List(node) => node.children.iter().collect(),
            Self::Branch(node) => node.arms.iter().flat_map(|arm| &arm.children).collect(),
            Self::RenderFunction(node) => node.children.iter().collect(),
            Self::CreateElement(node) => node.children.iter().collect(),
            Self::Text(_) | Self::Outlet(_) | Self::Invoke(_) | Self::Placeholder(_) => Vec::new(),
        }
    }

    /// Whether this node or a descendant generates a box outside its child list.
    pub fn has_generated_boxes(&self) -> bool {
        matches!(self, Self::Element(element) if element.generated_boxes.is_some())
            || self
                .children()
                .into_iter()
                .any(|child| child.has_generated_boxes())
    }

    /// Move every generated box to its painted position: before the first child or after
    /// the last. Layout and renderers draw this tree; source readers keep the original.
    pub fn attach_generated_boxes(&mut self) {
        if let Self::Element(element) = self
            && let Some(boxes) = element.generated_boxes.take()
        {
            let GeneratedBoxes {
                before,
                after,
                first_letter,
                first_line,
            } = *boxes;
            if let Some(before) = before {
                element.children.insert(0, before);
            }
            element.children.extend(after);
            // Descendants first: a nested block's own first letter wins over this one
            // (Chrome 160 applies only the innermost rule), and its `::before` text is in
            // place before this element searches.
            for child in &mut element.children {
                child.attach_generated_boxes();
            }
            if let Some(Node::Element(letter)) = first_letter {
                first_letter::wrap(element, letter);
            }
            element.children.extend(first_line);
            return;
        }
        for child in self.children_mut() {
            child.attach_generated_boxes();
        }
    }

    /// Mutable direct child nodes, including every branch arm.
    pub fn children_mut(&mut self) -> Vec<&mut Node> {
        match self {
            Self::Fragment(node) => node.children.iter_mut().collect(),
            Self::Element(node) => node.children.iter_mut().collect(),
            Self::Layer(node) => node.children.iter_mut().collect(),
            Self::Instance(node) => node.children.iter_mut().collect(),
            Self::List(node) => node.children.iter_mut().collect(),
            Self::Branch(node) => node
                .arms
                .iter_mut()
                .flat_map(|arm| &mut arm.children)
                .collect(),
            Self::RenderFunction(node) => node.children.iter_mut().collect(),
            Self::CreateElement(node) => node.children.iter_mut().collect(),
            Self::Text(_) | Self::Outlet(_) | Self::Invoke(_) | Self::Placeholder(_) => Vec::new(),
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// 1-based CSS Grid line bounds for one named area derived from `grid-template-areas`
/// (CSS Grid 1 §7.3).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridAreaBounds {
    pub row_start: u16,
    pub row_end: u16,
    pub column_start: u16,
    pub column_end: u16,
}

/// Whether `name` is a CSS Grid 1 §7.3 named cell token (a non-empty sequence of
/// CSS ident code points).
pub fn is_valid_grid_area_cell_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii())
}

/// Whether `name` is a valid unescaped CSS Grid 1 §8.3 `<custom-ident>` for named
/// grid line / area placement (excluding `auto`, `span`, `default`, and CSS-wide keywords).
pub fn is_valid_grid_line_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let is_ident_start = |c: char| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii();
    let is_ident_char =
        |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || !c.is_ascii();
    if first == '-' {
        let Some(second) = chars.next() else {
            return false;
        };
        if second != '-' && !is_ident_start(second) {
            return false;
        }
    } else if !is_ident_start(first) {
        return false;
    }
    if !chars.all(is_ident_char) {
        return false;
    }
    !matches!(
        name.to_ascii_lowercase().as_str(),
        "auto" | "span" | "default" | "inherit" | "initial" | "unset" | "revert" | "revert-layer"
    )
}

/// Validate a `grid-template-areas` cell matrix per CSS Grid 1 §7.3 and compute the
/// 1-based line bounds of each named area. Every row must be non-empty and have the
/// same column count, every named cell token must consist of ident code points, and
/// every named area must form a single filled rectangle.
pub fn grid_template_area_rects(
    rows: &[Vec<Option<String>>],
) -> Result<BTreeMap<String, GridAreaBounds>, &'static str> {
    if rows.is_empty() {
        return Err("grid-template-areas requires at least one row");
    }
    let cols = rows[0].len();
    if cols == 0 {
        return Err("Empty row string in grid-template-areas");
    }
    if rows.len() >= usize::from(u16::MAX) || cols >= usize::from(u16::MAX) {
        return Err("grid-template-areas exceeds line index range");
    }
    let mut spans: BTreeMap<&str, (usize, usize, usize, usize, usize)> = BTreeMap::new();
    for (row_index, row) in rows.iter().enumerate() {
        if row.len() != cols {
            return Err("Mismatched column count in grid-template-areas");
        }
        for (col_index, cell) in row.iter().enumerate() {
            let Some(name) = cell.as_deref() else {
                continue;
            };
            if !is_valid_grid_area_cell_name(name) {
                return Err("Invalid named cell token in grid-template-areas");
            }
            let entry = spans
                .entry(name)
                .or_insert((row_index, row_index, col_index, col_index, 0));
            entry.0 = entry.0.min(row_index);
            entry.1 = entry.1.max(row_index);
            entry.2 = entry.2.min(col_index);
            entry.3 = entry.3.max(col_index);
            entry.4 += 1;
        }
    }
    let mut out = BTreeMap::new();
    for (name, (min_r, max_r, min_c, max_c, count)) in spans {
        let expected = (max_r - min_r + 1).checked_mul(max_c - min_c + 1);
        if expected != Some(count) {
            return Err("Non-rectangular named grid area in grid-template-areas");
        }
        out.insert(
            name.to_owned(),
            GridAreaBounds {
                row_start: (min_r + 1) as u16,
                row_end: (max_r + 2) as u16,
                column_start: (min_c + 1) as u16,
                column_end: (max_c + 2) as u16,
            },
        );
    }
    Ok(out)
}
