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

#[macro_use]
mod simple;
pub mod animation;
mod box_path;
mod built_css;
pub mod calculation;
mod clip_shape;
mod component;
mod condition;
mod control;
mod declaration;
mod document_ancestry;
mod document_element;
mod document_style;
mod drawing;
mod edge;
mod environment;
mod execution;
mod fill;
mod first_letter;
mod font;
mod font_containers;
mod font_face;
mod font_palette;
mod grid_areas;
mod image_alpha;
mod item_schema;
mod json;
mod length;
mod length_sum;
mod list_items;
mod list_marker;
mod mesh_gradient;
mod model;
mod motion;
mod nodes;
mod number;
mod page_styles;
mod particles;
pub mod parts;
mod property;
mod reader;
mod ripple;
mod role;
mod screen;
mod settled;
mod shadow;
mod shared_styles;
mod slot;
mod source;
mod stylesheet;
mod symbol;
mod tab_stops;
mod text_selection;
mod text_shadow;
mod token;
mod transform;
mod tree;
mod type_ref;
mod undrawn;
mod validate;
mod value;
mod viewport_gutter;

pub use box_path::{BoxPathSegment, BoxPathShape, ClipShapeBoxPath};
pub use built_css::cascade::{
    BuiltCssCandidateSet, BuiltCssCascade, BuiltCssDeclaration, BuiltCssKeyframe,
    BuiltCssKeyframes, BuiltCssLayer, BuiltCssLonghand, BuiltCssRegisteredProperty, BuiltCssRule,
    BuiltCssSupportBaseline, BuiltCssSupportEngine, BuiltCssUnknownSheet,
};
pub use built_css::condition::{
    BuiltCssContainerCondition, BuiltCssContainerLogic, BuiltCssMediaCondition, MediaContrast,
    MediaForcedColors, MediaHover, MediaPointer, MediaReducedMotion,
};
pub use built_css::selector::{
    CssAttributeOperator, CssAttributeSelector, CssCombinator, CssPseudoClass, CssSelectorAst,
    CssSelectorCompound,
};
pub use clip_shape::{
    ClipShape, ClipShapeBox, ClipShapeCenter, ClipShapeCenterAxis, ClipShapeCircle,
    ClipShapeCircleShape, ClipShapeClip, ClipShapeCornerRadius, ClipShapeCorners, ClipShapeEllipse,
    ClipShapeEllipseShape, ClipShapeFillRule, ClipShapeInset, ClipShapeInsets, ClipShapePath,
    ClipShapePathShape, ClipShapePoint, ClipShapePolygon, ClipShapePolygonShape,
    ClipShapeRadialExtent, ClipShapeRadius, ClipShapeRay, ClipShapeRayShape, ClipShapeRaySize,
    ClipShapeRect, ClipShapeRectAuto, ClipShapeRectEdge, ClipShapeRectEdges, ClipShapeReferenceBox,
    ClipShapeXywh, ClipShapeXywhRect, PathSegment, path_segment_numbers,
};
pub use component::Component;
pub use condition::Interaction;
pub use control::{Control, ControlPart, ControlState, ThemeColor};
pub use declaration::{
    BuiltCssCascadeIncompleteness, BuiltCssCascadeProof, BuiltCssCascadeReference,
    FontSizeEvidence, StyleDeclarationProvenance, StyleSource, StyleSyntax, UnmodeledStyle,
    UnresolvedStyle,
};
pub use document_ancestry::{
    DocumentAncestryBuild, DocumentAncestryBuildInput, DocumentAncestryEndpoint,
    DocumentAncestryIdentity, DocumentAncestryProof,
};
pub use document_element::{ClassDisplay, DocumentElementFacts, DocumentElementStyle};
pub use document_style::{
    DocumentStyle, ReadableStylesheet, ScreenStyleEvidence, StyleEvidenceKind, UnreadableStylesheet,
};
pub use drawing::{
    DrawBlend, DrawColorSpace, DrawCommand, DrawFillRule, DrawFilter, DrawFont, DrawImagePaint,
    DrawImageSource, DrawInterpolation, DrawLineCap, DrawLineJoin, DrawMesh, DrawMeshGradient,
    DrawPaint, DrawPaintSource, DrawPath, DrawSegment, DrawShadow, DrawSpread, DrawStop,
    DrawStroke, DrawTextAlign, DrawTextBaseline, DrawTile, Drawing, DrawingSource, ExecutedProgram,
    ExecutionTool, PictureExecution, ProgramArgument, ProgramEffect, ReplacedElement,
};
pub use edge::{
    Edge, EdgeKind, EdgeTarget, RedirectEdge, RedirectResolution, RedirectTarget, normalize_route,
};
pub use environment::{
    ColorScheme, EnvironmentFact, ExpansionEnvironment, FontSizeMinimums, LanguageSource,
    SafeAreaInsets, ScrollbarEnvironment, ScrollbarType,
};
pub use execution::{
    ExecutedDocument, ExecutionDeterminismEvidence, ExecutionTimeEvidence, ExecutionTimeState,
    MockValue, RemoteResource, RemoteResourceKind,
};
pub use fill::{
    FillAxisPosition, FillBlendMode, FillBox, FillColorSpace, FillColorStop, FillCorner,
    FillHueDirection, FillImageReference, FillInterpolation, FillLayer, FillPaint, FillPosition,
    FillRadialExtent, FillRadialShape, FillRadius, FillRepeat, FillRepeatMode, FillSize,
    FilterOperation, MaskComposite, MaskMode,
};
pub use font::{FontFeatureSetting, FontVariationAxis, FontVariationAxisOrigin};
pub use font_containers::{
    FONT_EXTENSIONS, font_extension, font_format_supported, font_magic_matches,
    font_tech_supported, font_type_of,
};
pub use font_face::{
    FontFace, FontFaceScreenApplicability, FontFaceScreenEvidence, FontFaceSettings, FontSource,
    static_font_sheet_screen_evidence,
};
pub use font_palette::{FontPaletteValues, PaletteOverride};
pub use grid_areas::{
    GridAreaBounds, grid_template_area_rects, is_valid_grid_area_cell_name, is_valid_grid_line_name,
};
pub use image_alpha::ImageAlpha;
pub use item_schema::{Field, ItemSchema};
pub use json::ScreenEdge;
pub use length::{Length, LengthExpressionNode, LengthUnit, RoundStrategy, anchor_side_valid};
pub use length_sum::{LengthSum, LengthTerms};
pub use list_marker::{
    ListMarker, ListMarkerContent, ListMarkerFont, ListMarkerFontResolved, ListMarkerPosition,
};
pub use mesh_gradient::{
    FillMeshCurve, FillMeshGradient, FillMeshHandle, FillMeshPatch, FillMeshPoint,
};
pub use model::{Diagnostic, SourceModel, resolve_redirect};
pub use motion::{Motion, MotionEasing, MotionTrigger, PresencePhase, ReducedMotion};
pub use page_styles::{PageStyleGroup, PageStyleOffset, PageStyleSource, PageStyles};
pub use particles::{
    Particle, ParticleCell, ParticleOrder, ParticleOrigin, ParticlePicture, ParticlePlace,
    ParticleView, Particles,
};
pub use property::{RETIRED_KEYWORDS, RETIRED_STYLES, StyleProperty, retired_keyword};
pub use reader::{ReaderCapabilities, ReaderFeature};
pub use ripple::{Ripple, RippleGlitter};
pub use role::{ElementRole, ElementRoleProvenance};
pub use screen::{NoElement, Screen, ScreenDeparture, ShownState};
pub use settled::{role_tag, settled, settles};
pub use shadow::{
    ShadowAssignedNode, ShadowAssignedNodeKind, ShadowRootMode, ShadowRootOmission,
    ShadowRootProjection, ShadowSlot, ShadowSlotAssignment, ShadowStyleSheet, ShadowStyleSheetKind,
    ShadowStyleSheetStatus,
};
pub use shared_styles::{share_styles, shares_styles, unshare_styles, unshared_text};
pub use simple::{
    PLACEMENT_AREA, PLACEMENT_TACTICS, SIMPLE_STYLES, SNAP_ALIGNMENTS, ShapeKind, SimpleInitial,
    SimpleStyle, SimpleValue, WILL_CHANGE, element_reference_id, layout_pending,
    layout_pending_style,
};
pub use slot::{
    FetchRead, Measurement, MeasurementKind, SessionRead, SessionReadMechanism, SessionShapeProof,
    SessionShapeProofKind, SessionWrite, Slot, SlotKind,
};
pub use source::{Extractor, Language, Location, Origin, SourceFile};
pub use stylesheet::StylesheetContainerProof;
pub use symbol::{Symbol, SymbolDrawing, SymbolGlyph, SymbolPath, SymbolSet};
pub use tab_stops::{MAX_TAB_STOPS, TabAlignment, TabStopSpec, parse_tab_stops};
pub use text_selection::{
    Highlight, TextPoint, TextSelection, literal_text, problems as text_selection_problems,
    text_nodes,
};
pub use text_shadow::{MAX_TEXT_SHADOWS, TextShadowLayer};
pub use token::{Token, TokenGroup};
pub use transform::{
    AffineMatrix, ContainerPercentages, Matrix3dOperation, MatrixOperation, OffsetOperation,
    OffsetSlot, PerspectiveDepth, PerspectiveOperation, Rotate3dOperation, RotateAxisDegrees,
    RotateDegrees, RotateOperation, ScaleAxes, ScaleOperation, SkewDegrees, SkewOperation,
    TransformOperation, TranslateAxes, TranslateInContainerOperation, TranslateOperation,
};
pub use tree::{
    Arm, BindingPattern, Branch, CallerClassSource, Condition, CreateElement, Element,
    ElementClassEvidence, ElementClassFact, ElementClassPresence, Expr, Fragment,
    GENERATED_AFTER_TAG, GENERATED_BEFORE_TAG, GENERATED_COPY_TAG, GENERATED_FIRST_LETTER_TAG,
    GENERATED_FIRST_LINE_TAG, GeneratedBoxes, GeneratedString, GeneratedText, Instance, Invoke,
    Layer, List, Match, Node, OmittedComponentAncestor, Outlet, Placeholder, ProgramStatement,
    ProvidedValue, RegistryClass, RegistryClassConfig, RegistryClassHelper,
    RegistryCvaCompoundVariant, RenderFunction, ShadowRoot, StyleDeclaration, Text,
    shows_no_children,
};
pub use type_ref::TypeRef;
pub use undrawn::LAYOUTS_USED_UP;
pub use validate::{ModelError, style_keywords, validate, validate_and_find_node};
pub use value::{
    FractionTrack, GridTrack, GridTrackKeyword, ImageSliceRepeat, ImageSliceRepeatAxes,
    MinMaxTrack, NineSliceAmount, NineSliceEdges, NineSliceKeyword, NineSliceRepeat,
    NineSliceRepeatAxes, PENDING_CSS_CALCULATION, ReflectionDirection, StyleValue,
};
pub use viewport_gutter::{AskedGutter, ViewportGutter, scrollbar_space};

/// Returns whether a typed style value is representable for a model property.
/// Expansion uses this before replacing an unresolved cascade declaration. A map may still hold
/// a [retired word](RETIRED_KEYWORDS), but nothing new writes one.
pub fn accepts_style_value(property: StyleProperty, value: &StyleValue) -> bool {
    !retired_keyword(property, value) && validate::accepts(property, value)
}

/// The only schema version this module reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

#[cfg(test)]
mod tests;
