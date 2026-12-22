//! Model-painted desktop cards (#1611, #1493).
//!
//! A card's default picture comes from the run's archived versioned model. Saved
//! `dui map` runs carry two schema-v1 models: `expanded-model.json` (screen components
//! statically expanded by `dui-expand`, so multi-component and multi-root screens lay
//! out completely) and `source-model.json` (the unexpanded source model). The expanded
//! model is preferred; the source model is the fallback for runs or screens without it.
//! The chosen model is validated with `dui-core`, laid out with `dui-layout`, and
//! flattened here into paint operations at the exact `dui-layout` viewport coordinates.
//! This module reads files only in [`load_run_model`] and never consults a captured
//! PNG. `--capture` PNGs stay optional verification evidence in the viewer.
//!
//! Nothing is invented. A screen without a model, or one whose model cannot be laid out,
//! becomes [`CardModel::Unrenderable`] with a reason. Gaps that still allow a picture
//! (dynamic nodes the desktop cannot expand, paints it does not draw) are listed in
//! [`CardPaint::unverified`].

use base64::Engine as _;
use dui_core::source_model::{self as sm, SourceModel};
use dui_layout::{BoxNode, DeterministicTextMeasurer, LayoutInput, layout_model};
use gpui_kit::RenderImage;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fmt, fs,
    path::{Path, PathBuf},
    sync::Arc,
};

/// The unexpanded source model `dui map` writes next to `report.json` and `graph.json`.
pub const DEFAULT_MODEL_FILE: &str = "source-model.json";
/// The additive expanded screen model `dui map` writes beside `source-model.json`.
pub const DEFAULT_EXPANDED_MODEL_FILE: &str = "expanded-model.json";

/// Initial containing block canvas colour (CSS Color 4 `Canvas` in a light scheme).
const CANVAS_RGBA: u32 = 0xffff_ffff;
/// Initial `color` (CSS Color 4 `CanvasText` in a light scheme).
const CANVAS_TEXT_RGBA: u32 = 0x0000_00ff;
const ROOT_FONT_SIZE: f64 = 16.0;
/// Upper bound on decoded replaced-content bytes per image.
const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;
/// Upper bound on a rasterized inline SVG edge, in device pixels.
const MAX_SVG_EDGE: u32 = 4096;
/// Inline SVGs are rasterized at twice their layout size so cards stay sharp on 2x
/// displays; the raster is then painted into the exact layout rectangle.
const SVG_RASTER_SCALE: f32 = 2.0;

/// One archived model file of a run.
#[derive(Clone, Debug)]
pub enum ModelLoad {
    Loaded(Arc<SourceModel>),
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

/// The run-level models, loaded once per run. The expanded model is preferred.
#[derive(Clone, Debug)]
pub struct RunModel {
    pub expanded: ModelLoad,
    pub source: ModelLoad,
}

impl RunModel {
    pub fn missing() -> Self {
        Self {
            expanded: ModelLoad::Missing,
            source: ModelLoad::Missing,
        }
    }

    /// A run with only a source model (no expanded archive).
    #[cfg(test)]
    pub fn source_only(model: SourceModel) -> Self {
        Self {
            expanded: ModelLoad::Missing,
            source: ModelLoad::Loaded(Arc::new(model)),
        }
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
    let Ok(text) = fs::read_to_string(path) else {
        return ModelLoad::Missing;
    };
    match SourceModel::from_json(&text) {
        Ok(model) => ModelLoad::Loaded(Arc::new(model)),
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
        source: load_model_file(&declared_model_file(run_dir)),
    }
}

/// Flattened, viewport-space paint for one card.
#[derive(Clone, Debug, PartialEq)]
pub struct CardPaint {
    pub viewport_width: f32,
    pub viewport_height: f32,
    /// Height of the laid-out root box; may exceed the viewport.
    pub content_height: f32,
    pub canvas: u32,
    /// The archived model this card was painted from.
    pub origin: ModelOrigin,
    /// Paint operations in painter order.
    pub ops: Vec<PaintOp>,
    /// Gaps that keep the picture `unverified`.
    pub unverified: Vec<String>,
}

impl CardPaint {
    /// Every operation in painter order, with clip groups flattened.
    pub fn flat_ops(&self) -> Vec<&PaintOp> {
        fn walk<'a>(ops: &'a [PaintOp], out: &mut Vec<&'a PaintOp>) {
            for op in ops {
                out.push(op);
                if let PaintOp::Clip { ops, .. } = op {
                    walk(ops, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.ops, &mut out);
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    fn inset(self, top: f32, right: f32, bottom: f32, left: f32) -> Rect {
        Rect {
            x: self.x + left,
            y: self.y + top,
            width: (self.width - left - right).max(0.0),
            height: (self.height - top - bottom).max(0.0),
        }
    }

    fn dilate(self, amount: f32) -> Rect {
        Rect {
            x: self.x - amount,
            y: self.y - amount,
            width: (self.width + 2.0 * amount).max(0.0),
            height: (self.height + 2.0 * amount).max(0.0),
        }
    }

    fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// Corner radii: top-left, top-right, bottom-right, bottom-left.
pub type Radii = [f32; 4];

/// A border or outline stroke pattern (CSS Backgrounds 3 `<line-style>` subset).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StrokeStyle {
    Solid,
    Dashed,
    Dotted,
}

/// One painted border side or outline ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub width: f32,
    pub rgba: u32,
    pub style: StrokeStyle,
}

/// One outer `box-shadow` layer, in viewport pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub rgba: u32,
}

/// `text-decoration-line` values the painter draws.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Decoration {
    pub underline: bool,
    pub line_through: bool,
    pub overline: bool,
}

impl Decoration {
    pub fn any(self) -> bool {
        self.underline || self.line_through || self.overline
    }
}

/// Decoded replaced content (BGRA, GPUI's sprite order), shared by every paint of a card.
#[derive(Clone)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub image: Arc<RenderImage>,
}

impl PartialEq for Raster {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.image == other.image
    }
}

impl fmt::Debug for Raster {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Raster({}x{})", self.width, self.height)
    }
}

/// What a replaced element paints.
#[derive(Clone, Debug, PartialEq)]
pub enum ImageKind {
    /// An inline `<svg>` serialized from the model and rasterized.
    Svg { markup: String },
    /// An `<img>` whose bytes are carried by the model (`data:` URL).
    Bitmap,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaintOp {
    /// Outer drop shadows, farthest first. Inset shadows are never faked.
    Shadow {
        rect: Rect,
        radii: Radii,
        shadows: Vec<Shadow>,
    },
    Fill {
        rect: Rect,
        rgba: u32,
        radii: Radii,
    },
    /// The border ring of a box; sides are top, right, bottom, left. A zero-width
    /// side paints nothing.
    Border {
        rect: Rect,
        radii: Radii,
        sides: [Stroke; 4],
    },
    /// An `outline` ring, already grown by `outline-width` + `outline-offset`.
    Outline {
        rect: Rect,
        radii: Radii,
        stroke: Stroke,
    },
    /// `overflow` clipping: `ops` paint only inside `rect` with rounded `radii`.
    Clip {
        rect: Rect,
        radii: Radii,
        ops: Vec<PaintOp>,
    },
    Text {
        /// Left edge of the fragment.
        x: f32,
        /// Top of the fragment's line box.
        y: f32,
        width: f32,
        height: f32,
        baseline: f32,
        text: String,
        font_family: String,
        font_size: f32,
        font_weight: f32,
        italic: bool,
        rgba: u32,
        decoration: Decoration,
        decoration_rgba: u32,
        text_shadows: Vec<crate::text_shadow::Layer>,
    },
    /// A list marker symbol (`disc`, `circle`, `square`) at its layout rectangle.
    Marker {
        rect: Rect,
        kind: String,
        rgba: u32,
    },
    /// Replaced content painted into `draw`, clipped to the content box `rect`.
    Image {
        rect: Rect,
        draw: Rect,
        radii: Radii,
        kind: ImageKind,
        raster: Raster,
        opacity: f32,
    },
    /// A model placeholder node: drawn as a labelled strip, never as invented UI.
    Placeholder {
        rect: Rect,
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardModel {
    Painted(Arc<CardPaint>),
    Unrenderable(String),
}

/// The model screen a desktop screen row stands for: same id, or the route the run
/// recorded as its path. No fuzzy matching.
pub fn find_model_screen<'a>(
    model: &'a SourceModel,
    screen_id: &str,
    path: &str,
) -> Option<&'a sm::Screen> {
    model
        .screens
        .iter()
        .find(|screen| screen.id == screen_id)
        .or_else(|| {
            model
                .screens
                .iter()
                .find(|screen| screen.route.as_deref() == Some(path))
        })
        .or_else(|| {
            model
                .screens
                .iter()
                .find(|screen| screen.route_template.as_deref() == Some(path))
        })
}

/// Build the card for one screen of a run at one viewport.
///
/// The expanded model is tried first; when it is absent, invalid or has no matching
/// screen, the source model is used. A screen matched in the expanded model is painted
/// from it even when that fails, so a failure is reported rather than hidden.
pub fn card_for_screen(
    run_model: &RunModel,
    screen_id: &str,
    path: &str,
    viewport_width: u32,
    viewport_height: u32,
) -> CardModel {
    let mut notes = Vec::new();
    if let ModelLoad::Loaded(model) = &run_model.expanded
        && let Some(screen) = find_model_screen(model, screen_id, path)
    {
        return paint_component(
            model,
            &screen.component,
            viewport_width,
            viewport_height,
            ModelOrigin::Expanded,
        );
    }
    if let ModelLoad::Invalid(reason) = &run_model.expanded {
        notes.push(format!(
            "invalid expanded model ({reason}); painted from the source model"
        ));
    }
    let model = match &run_model.source {
        ModelLoad::Loaded(model) => model,
        ModelLoad::Missing => {
            return CardModel::Unrenderable(match &run_model.expanded {
                ModelLoad::Missing => "no source model archived for this run".to_owned(),
                ModelLoad::Invalid(reason) => format!("invalid expanded model: {reason}"),
                ModelLoad::Loaded(_) => format!("source model has no screen for {path}"),
            });
        }
        ModelLoad::Invalid(reason) => {
            return CardModel::Unrenderable(format!("invalid source model: {reason}"));
        }
    };
    let Some(screen) = find_model_screen(model, screen_id, path) else {
        return CardModel::Unrenderable(format!("source model has no screen for {path}"));
    };
    match paint_component(
        model,
        &screen.component,
        viewport_width,
        viewport_height,
        ModelOrigin::Source,
    ) {
        CardModel::Painted(paint) if !notes.is_empty() => {
            let mut paint = Arc::unwrap_or_clone(paint);
            notes.extend(paint.unverified);
            paint.unverified = notes;
            CardModel::Painted(Arc::new(paint))
        }
        card @ (CardModel::Painted(_) | CardModel::Unrenderable(_)) => card,
    }
}

/// Lay out one model component with `dui-layout` and flatten it into paint operations.
pub fn paint_component(
    model: &SourceModel,
    component_id: &str,
    viewport_width: u32,
    viewport_height: u32,
    origin: ModelOrigin,
) -> CardModel {
    let Some(component) = model.component(component_id) else {
        return CardModel::Unrenderable(format!("component {component_id} is not in the model"));
    };
    let width = f64::from(viewport_width.max(1));
    let height = f64::from(viewport_height.max(1));
    let input = LayoutInput {
        component: component_id.to_owned(),
        width,
        height,
        root_font_size: None,
        font_scale: None,
        zoom: None,
        color_scheme: Some("light".to_owned()),
    };
    let mut measurer = DeterministicTextMeasurer::default();
    let tree = match layout_model(model, &input, &mut measurer) {
        Ok(tree) => tree,
        Err(error) => return CardModel::Unrenderable(format!("layout failed: {error}")),
    };

    let mut styles = StyleIndex::new(width, height);
    let mut root = std::borrow::Cow::Borrowed(&component.root);
    if root.has_generated_boxes() {
        root.to_mut().attach_generated_boxes();
    }
    styles.walk(&root, CANVAS_TEXT_RGBA);

    let mut emitter = Emitter {
        styles: &mut styles,
        unresolved_boxes: 0,
    };
    let mut ops = Vec::new();
    emitter.emit_box(&tree.root, CANVAS_TEXT_RGBA, 1.0, &mut ops);
    let unresolved_boxes = emitter.unresolved_boxes;

    let mut unverified = Vec::new();
    if !styles.dynamic.is_empty() {
        let kinds = styles
            .dynamic
            .iter()
            .map(|(kind, count)| format!("{count} {kind}"))
            .collect::<Vec<_>>()
            .join(", ");
        unverified.push(format!(
            "unexpanded dynamic nodes not drawn ({kinds}); run `dui open` to execute"
        ));
    }
    if unresolved_boxes > 0 {
        unverified.push(format!(
            "{unresolved_boxes} boxes with unresolved layout values"
        ));
    }
    unverified.extend(styles.paint_gaps.iter().map(|(gap, count)| {
        if *count > 1 {
            format!("{gap} ({count}×)")
        } else {
            gap.clone()
        }
    }));
    if ops.is_empty() {
        return CardModel::Unrenderable(if unverified.is_empty() {
            "model lays out no visible boxes".to_owned()
        } else {
            format!("model lays out no visible boxes: {}", unverified.join("; "))
        });
    }

    CardModel::Painted(Arc::new(CardPaint {
        viewport_width: width as f32,
        viewport_height: height as f32,
        content_height: tree.root.height.max(0.0) as f32,
        canvas: CANVAS_RGBA,
        origin,
        ops,
        unverified,
    }))
}

/// One side's declared border paint.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SidePaint {
    rgba: u32,
    /// `None` for `none` / `hidden` / undeclared (CSS initial `none`) or an unpainted style.
    style: Option<StrokeStyle>,
}

#[derive(Clone, Debug, PartialEq)]
struct OutlinePaint {
    width: f32,
    offset: f32,
    rgba: u32,
    style: StrokeStyle,
}

/// `object-fit` (`replacedContentFit`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Fit {
    #[default]
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

/// Replaced content collected from the model.
#[derive(Clone, Debug, PartialEq)]
enum Replaced {
    Svg(String),
    Bitmap(Raster),
}

/// Paint-relevant style facts of one model node.
#[derive(Clone, Debug, PartialEq)]
struct NodePaint {
    color: u32,
    fills: Vec<u32>,
    sides: [SidePaint; 4],
    radii: [Option<RadiusLength>; 4],
    opacity: f32,
    shadows: Vec<Shadow>,
    // None inherits. An empty list suppresses the ancestor's shadows.
    text_shadows: Option<Arc<[crate::text_shadow::Layer]>>,
    outline: Option<OutlinePaint>,
    clip_x: bool,
    clip_y: bool,
    decoration: Decoration,
    decoration_rgba: Option<u32>,
    z_index: i64,
    fit: Fit,
    /// `object-position` alignment fractions; offsets are not modelled here.
    position: (f32, f32),
    replaced: Option<Replaced>,
}

impl NodePaint {
    fn plain(color: u32) -> Self {
        Self {
            color,
            fills: Vec::new(),
            sides: [SidePaint {
                rgba: color,
                style: None,
            }; 4],
            radii: [None; 4],
            opacity: 1.0,
            shadows: Vec::new(),
            text_shadows: None,
            outline: None,
            clip_x: false,
            clip_y: false,
            decoration: Decoration::default(),
            decoration_rgba: None,
            z_index: 0,
            fit: Fit::Fill,
            position: (0.5, 0.5),
            replaced: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RadiusLength {
    Px(f32),
    Percent(f32),
}

/// Values a node passes to its descendants: inherited `color`, and text decorations,
/// which CSS Text Decoration 3 propagates to descendant text (with the decorating
/// box's decoration colour) rather than inheriting.
struct Inherited {
    color: u32,
    text_shadows: Option<Arc<[crate::text_shadow::Layer]>>,
    decoration: Decoration,
    decoration_rgba: Option<u32>,
}

impl Inherited {
    fn root(color: u32) -> Self {
        Self {
            color,
            text_shadows: None,
            decoration: Decoration::default(),
            decoration_rgba: None,
        }
    }

    /// Merge the ancestors' decorations into `paint` and return what its descendants see.
    fn propagate(&self, paint: &mut NodePaint) -> Inherited {
        if !paint.decoration.any() {
            paint.decoration_rgba = self.decoration_rgba;
        } else if paint.decoration_rgba.is_none() {
            paint.decoration_rgba = Some(paint.color);
        }
        paint.decoration = Decoration {
            underline: paint.decoration.underline || self.decoration.underline,
            line_through: paint.decoration.line_through || self.decoration.line_through,
            overline: paint.decoration.overline || self.decoration.overline,
        };
        if paint.text_shadows.is_none() {
            paint.text_shadows.clone_from(&self.text_shadows);
        }
        Inherited {
            color: paint.color,
            text_shadows: paint.text_shadows.clone(),
            decoration: paint.decoration,
            decoration_rgba: paint.decoration_rgba,
        }
    }
}

struct StyleIndex {
    viewport_width: f64,
    viewport_height: f64,
    nodes: BTreeMap<String, NodePaint>,
    dynamic: BTreeMap<&'static str, usize>,
    paint_gaps: BTreeMap<String, usize>,
}

impl StyleIndex {
    fn new(viewport_width: f64, viewport_height: f64) -> Self {
        Self {
            viewport_width,
            viewport_height,
            nodes: BTreeMap::new(),
            dynamic: BTreeMap::new(),
            paint_gaps: BTreeMap::new(),
        }
    }

    fn gap(&mut self, text: String) {
        *self.paint_gaps.entry(text).or_insert(0) += 1;
    }

    fn walk(&mut self, node: &sm::Node, inherited_color: u32) {
        self.walk_with(node, &Inherited::root(inherited_color));
    }

    fn walk_with(&mut self, node: &sm::Node, inherited: &Inherited) {
        match node {
            sm::Node::Element(element) => {
                let mut paint = self.resolve(&element.style, inherited.color);
                paint.replaced = self.replaced(element, paint.color);
                let next = inherited.propagate(&mut paint);
                self.nodes.insert(element.id.clone(), paint);
                for child in &element.children {
                    self.walk_with(child, &next);
                }
                if let Some(shadow) = &element.shadow_root
                    && let Some(children) = &shadow.children
                {
                    for child in children {
                        self.walk_with(child, &next);
                    }
                }
            }
            sm::Node::Layer(layer) => {
                let mut paint = self.resolve(&layer.style, inherited.color);
                let next = inherited.propagate(&mut paint);
                self.nodes.insert(layer.id.clone(), paint);
                for child in &layer.children {
                    self.walk_with(child, &next);
                }
            }
            sm::Node::Fragment(fragment) => {
                for child in &fragment.children {
                    self.walk_with(child, inherited);
                }
            }
            sm::Node::Text(text) => {
                let mut paint = NodePaint::plain(inherited.color);
                paint.text_shadows.clone_from(&inherited.text_shadows);
                paint.decoration = inherited.decoration;
                paint.decoration_rgba = inherited.decoration_rgba;
                self.nodes.insert(text.id.clone(), paint);
            }
            sm::Node::Placeholder(_) => {}
            sm::Node::Instance(_) => self.dynamic("instance"),
            sm::Node::Branch(_) => self.dynamic("branch"),
            sm::Node::List(_) => self.dynamic("list"),
            sm::Node::Outlet(_) => self.dynamic("outlet"),
            sm::Node::RenderFunction(_) => self.dynamic("render function"),
            sm::Node::Invoke(_) => self.dynamic("invoke"),
            sm::Node::CreateElement(_) => self.dynamic("createElement"),
        }
    }

    fn dynamic(&mut self, kind: &'static str) {
        *self.dynamic.entry(kind).or_insert(0) += 1;
    }

    /// Replaced content an element carries in the model: an inline `<svg>` subtree
    /// serialized from literal attributes, or an `<img>` whose `src` is a `data:` URL.
    /// Anything unproven is reported, never guessed.
    fn replaced(&mut self, element: &sm::Element, color: u32) -> Option<Replaced> {
        if element.drawing.is_some() {
            // The viewer's GPUI painter draws drawings; this card does not yet.
            self.gap("drawing not painted in the model card".to_owned());
            return None;
        }
        match element.tag.as_str() {
            "svg" => match serialize_svg(element, color, self.viewport_width) {
                Ok((markup, issues)) => {
                    for issue in issues {
                        self.gap(format!("inline SVG style not painted: {issue}"));
                    }
                    Some(Replaced::Svg(markup))
                }
                Err(reason) => {
                    self.gap(format!("inline SVG not painted: {reason}"));
                    None
                }
            },
            "img" => {
                let src = match element.props.get("src") {
                    Some(sm::Expr::Literal {
                        value: Value::String(src),
                    }) => src.clone(),
                    Some(_) => {
                        self.gap("image with an unresolved src not painted".to_owned());
                        return None;
                    }
                    None => return None,
                };
                match decode_data_image(&src) {
                    Ok(raster) => Some(Replaced::Bitmap(raster)),
                    Err(reason) => {
                        self.gap(format!("image not painted: {reason}"));
                        None
                    }
                }
            }
            _ => None,
        }
    }

    /// Winning paint declarations, in source order, for the light scheme at this
    /// viewport width. Interaction and expression conditions do not hold for a
    /// default card, matching `dui-layout`.
    fn resolve(
        &mut self,
        declarations: &[sm::StyleDeclaration],
        inherited_color: u32,
    ) -> NodePaint {
        let mut winners: BTreeMap<sm::StyleProperty, sm::StyleValue> = BTreeMap::new();
        let mut shadow_declared = false;
        for declaration in declarations {
            if !condition_holds(declaration.when.as_ref(), self.viewport_width) {
                continue;
            }
            if !is_paint_property(declaration.property) {
                continue;
            }
            shadow_declared |= declaration.property == sm::StyleProperty::TextShadow;
            match resolved_value(&declaration.value, 0) {
                Some(value) => {
                    winners.insert(declaration.property, value);
                }
                None => {
                    winners.remove(&declaration.property);
                    self.gap(format!(
                        "unresolved {} value not painted",
                        property_label(declaration.property)
                    ));
                }
            }
        }

        let mut paint = NodePaint::plain(inherited_color);
        match winners.get(&sm::StyleProperty::Color) {
            Some(sm::StyleValue::Color { value, .. }) => {
                if let Some(rgba) = parse_hex(value) {
                    paint.color = rgba;
                }
            }
            Some(sm::StyleValue::Keyword { value }) if value == "currentcolor" => {}
            Some(_) => self.gap("non-colour text colour not painted".to_owned()),
            None => {}
        }
        match winners.get(&sm::StyleProperty::TextShadow) {
            Some(sm::StyleValue::TextShadows { layers }) => {
                // Font-relative values are resolved on the declaring element by expansion.
                let viewport = dui_layout::Size2 {
                    width: self.viewport_width,
                    height: self.viewport_height,
                };
                let px = |length: &sm::Length| {
                    dui_layout::paint_length_px(length, viewport, ROOT_FONT_SIZE, 1., None)
                        .map(|px| px as f32)
                };
                paint.text_shadows = Some(
                    crate::text_shadow::resolve(layers, px, parse_hex).unwrap_or_else(|| {
                        self.gap("unresolved text shadow lengths or color".to_owned());
                        Arc::from([])
                    }),
                );
            }
            Some(sm::StyleValue::Keyword { value }) if value == "inherit" => {}
            _ if shadow_declared => paint.text_shadows = Some(Arc::from([])),
            _ => {}
        }
        for property in [sm::StyleProperty::Background, sm::StyleProperty::FillLayers] {
            if let Some(background) = winners.get(&property).cloned() {
                self.fills(&background, &mut paint);
            }
        }
        self.borders(&winners, &mut paint);

        let uniform = winners
            .get(&sm::StyleProperty::BorderRadius)
            .and_then(radius_of);
        for (index, corner) in [
            sm::StyleProperty::BorderTopLeftRadius,
            sm::StyleProperty::BorderTopRightRadius,
            sm::StyleProperty::BorderBottomRightRadius,
            sm::StyleProperty::BorderBottomLeftRadius,
        ]
        .into_iter()
        .enumerate()
        {
            paint.radii[index] = winners.get(&corner).and_then(radius_of).or(uniform);
        }
        if let Some(sm::StyleValue::Number { value }) = winners.get(&sm::StyleProperty::Opacity) {
            paint.opacity = (*value as f32).clamp(0.0, 1.0);
        }
        if let Some(sm::StyleValue::Keyword { value }) = winners.get(&sm::StyleProperty::BoxShadow)
        {
            let (shadows, gaps) = parse_box_shadow(value);
            paint.shadows = shadows;
            for gap in gaps {
                self.gap(gap);
            }
        }
        paint.outline = self.outline(&winners, paint.color);
        let clips = |property| {
            matches!(
                winners.get(&property),
                Some(sm::StyleValue::Keyword { value })
                    if matches!(value.as_str(), "hidden" | "clip" | "scroll" | "auto")
            )
        };
        paint.clip_x = clips(sm::StyleProperty::OverflowX);
        paint.clip_y = clips(sm::StyleProperty::OverflowY);
        if let Some(sm::StyleValue::Keyword { value }) =
            winners.get(&sm::StyleProperty::TextDecorationLine)
        {
            for word in value.split_whitespace() {
                match word {
                    "underline" => paint.decoration.underline = true,
                    "line-through" => paint.decoration.line_through = true,
                    "overline" => paint.decoration.overline = true,
                    "none" => {}
                    other => self.gap(format!("text-decoration-line {other} not painted")),
                }
            }
        }
        paint.decoration_rgba = winners
            .get(&sm::StyleProperty::TextDecorationColor)
            .and_then(|value| color_of(value, paint.color));
        if let Some(sm::StyleValue::Number { value }) = winners.get(&sm::StyleProperty::ZIndex) {
            paint.z_index = *value as i64;
        }
        if let Some(sm::StyleValue::Keyword { value }) =
            winners.get(&sm::StyleProperty::ReplacedContentFit)
        {
            paint.fit = match value.as_str() {
                "contain" => Fit::Contain,
                "cover" => Fit::Cover,
                "none" => Fit::None,
                "scale-down" => Fit::ScaleDown,
                _ => Fit::Fill,
            };
        }
        if let Some(sm::StyleValue::Position { x, y }) =
            winners.get(&sm::StyleProperty::ReplacedContentPosition)
        {
            if x.offset.is_some() || y.offset.is_some() {
                self.gap("object-position offset not painted".to_owned());
            }
            paint.position = (x.alignment as f32, y.alignment as f32);
        }
        paint
    }

    fn fills(&mut self, background: &sm::StyleValue, paint: &mut NodePaint) {
        if let sm::StyleValue::Color { value, .. } = background {
            if let Some(rgba) = parse_hex(value) {
                paint.fills.push(rgba);
            }
            return;
        }
        if let sm::StyleValue::FillLayers { layers } = background {
            // Image layers paint above `background` (the background colour); an empty
            // list resets earlier layers only, never the colour beneath them.
            for layer in layers {
                if let sm::FillPaint::Solid { color } = &layer.paint {
                    if let Some(rgba) = parse_hex(color) {
                        paint.fills.push(rgba);
                    }
                } else {
                    self.gap("gradient or image background not painted".to_owned());
                }
            }
            return;
        }
        if let sm::StyleValue::Keyword { value } = background
            && (value == "transparent" || value == "none")
        {
            return;
        }
        self.gap("background value not painted".to_owned());
    }

    fn borders(
        &mut self,
        winners: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        paint: &mut NodePaint,
    ) {
        let sides = [
            (
                sm::StyleProperty::BorderTopColor,
                sm::StyleProperty::BorderTopStyle,
            ),
            (
                sm::StyleProperty::BorderRightColor,
                sm::StyleProperty::BorderRightStyle,
            ),
            (
                sm::StyleProperty::BorderBottomColor,
                sm::StyleProperty::BorderBottomStyle,
            ),
            (
                sm::StyleProperty::BorderLeftColor,
                sm::StyleProperty::BorderLeftStyle,
            ),
        ];
        let mut unpainted = std::collections::BTreeSet::new();
        for (index, (color, style)) in sides.into_iter().enumerate() {
            let rgba = winners
                .get(&color)
                .or_else(|| winners.get(&sm::StyleProperty::BorderColor))
                .and_then(|value| color_of(value, paint.color))
                .unwrap_or(paint.color);
            let keyword = match winners
                .get(&style)
                .or_else(|| winners.get(&sm::StyleProperty::BorderStyle))
            {
                Some(sm::StyleValue::Keyword { value }) => value.as_str(),
                _ => "none",
            };
            let style = match keyword {
                "solid" => Some(StrokeStyle::Solid),
                "dashed" => Some(StrokeStyle::Dashed),
                "dotted" => Some(StrokeStyle::Dotted),
                "none" | "hidden" => None,
                other => {
                    unpainted.insert(other.to_owned());
                    None
                }
            };
            paint.sides[index] = SidePaint { rgba, style };
        }
        for style in unpainted {
            self.gap(format!("border-style {style} not painted"));
        }
    }

    fn outline(
        &mut self,
        winners: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
        current: u32,
    ) -> Option<OutlinePaint> {
        let style = match winners.get(&sm::StyleProperty::OutlineStyle) {
            Some(sm::StyleValue::Keyword { value }) => match value.as_str() {
                "solid" => StrokeStyle::Solid,
                "dashed" => StrokeStyle::Dashed,
                "dotted" => StrokeStyle::Dotted,
                "none" | "hidden" => return None,
                other => {
                    self.gap(format!("outline-style {other} not painted"));
                    return None;
                }
            },
            _ => return None,
        };
        let width = match winners.get(&sm::StyleProperty::OutlineWidth) {
            Some(sm::StyleValue::Keyword { value }) => match value.as_str() {
                "thin" => 1.0,
                "medium" => 3.0,
                "thick" => 5.0,
                _ => return None,
            },
            Some(value) => match length_px(value) {
                Some(width) => width,
                None => {
                    self.gap("outline-width value not painted".to_owned());
                    return None;
                }
            },
            // CSS initial `medium`.
            None => 3.0,
        };
        if width <= 0.0 {
            return None;
        }
        let offset = winners
            .get(&sm::StyleProperty::OutlineOffset)
            .and_then(length_px)
            .unwrap_or(0.0);
        let rgba = winners
            .get(&sm::StyleProperty::OutlineColor)
            .and_then(|value| color_of(value, current))
            .unwrap_or(current);
        Some(OutlinePaint {
            width,
            offset,
            rgba,
            style,
        })
    }
}

fn is_paint_property(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::Color
            | sm::StyleProperty::Background
            | sm::StyleProperty::FillLayers
            | sm::StyleProperty::BorderColor
            | sm::StyleProperty::BorderTopColor
            | sm::StyleProperty::BorderRightColor
            | sm::StyleProperty::BorderBottomColor
            | sm::StyleProperty::BorderLeftColor
            | sm::StyleProperty::BorderStyle
            | sm::StyleProperty::BorderTopStyle
            | sm::StyleProperty::BorderRightStyle
            | sm::StyleProperty::BorderBottomStyle
            | sm::StyleProperty::BorderLeftStyle
            | sm::StyleProperty::BorderRadius
            | sm::StyleProperty::BorderTopLeftRadius
            | sm::StyleProperty::BorderTopRightRadius
            | sm::StyleProperty::BorderBottomRightRadius
            | sm::StyleProperty::BorderBottomLeftRadius
            | sm::StyleProperty::Opacity
            | sm::StyleProperty::TextShadow
            | sm::StyleProperty::BoxShadow
            | sm::StyleProperty::OutlineColor
            | sm::StyleProperty::OutlineStyle
            | sm::StyleProperty::OutlineWidth
            | sm::StyleProperty::OutlineOffset
            | sm::StyleProperty::OverflowX
            | sm::StyleProperty::OverflowY
            | sm::StyleProperty::TextDecorationLine
            | sm::StyleProperty::TextDecorationColor
            | sm::StyleProperty::ZIndex
            | sm::StyleProperty::ReplacedContentFit
            | sm::StyleProperty::ReplacedContentPosition
    )
}

fn property_label(property: sm::StyleProperty) -> &'static str {
    use sm::StyleProperty as P;
    if property == P::Color {
        "color"
    } else if matches!(property, P::Background | P::FillLayers) {
        "background"
    } else if property == P::Opacity {
        "opacity"
    } else if property == P::TextShadow {
        "text shadow"
    } else if property == P::BoxShadow {
        "box-shadow"
    } else if matches!(
        property,
        P::OutlineColor | P::OutlineStyle | P::OutlineWidth | P::OutlineOffset
    ) {
        "outline"
    } else if matches!(property, P::OverflowX | P::OverflowY) {
        "overflow"
    } else if matches!(property, P::TextDecorationLine | P::TextDecorationColor) {
        "text decoration"
    } else if property == P::ZIndex {
        "z-index"
    } else if matches!(property, P::ReplacedContentFit | P::ReplacedContentPosition) {
        "object fit"
    } else if matches!(
        property,
        P::BorderRadius
            | P::BorderTopLeftRadius
            | P::BorderTopRightRadius
            | P::BorderBottomRightRadius
            | P::BorderBottomLeftRadius
    ) {
        "border radius"
    } else {
        "border"
    }
}

fn condition_holds(condition: Option<&sm::Condition>, viewport_width: f64) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if condition.interaction.is_some() || condition.expr.is_some() || condition.highlight.is_some() {
        return false;
    }
    if matches!(condition.color_scheme, Some(sm::ColorScheme::Dark)) {
        return false;
    }
    let px = |length: &sm::Length| {
        if matches!(length.unit, sm::LengthUnit::Px) {
            Some(length.value)
        } else if matches!(length.unit, sm::LengthUnit::Rem | sm::LengthUnit::Em) {
            Some(length.value * ROOT_FONT_SIZE)
        } else {
            None
        }
    };
    if let Some(min) = &condition.min_width {
        match px(min) {
            Some(min) if viewport_width + f64::EPSILON >= min => {}
            _ => return false,
        }
    }
    if let Some(max) = &condition.max_width {
        match px(max) {
            Some(max) if viewport_width - f64::EPSILON <= max => {}
            _ => return false,
        }
    }
    true
}

fn resolved_value(value: &sm::StyleValue, depth: usize) -> Option<sm::StyleValue> {
    if depth > 8 || matches!(value, sm::StyleValue::Unresolved { .. }) {
        return None;
    }
    if let sm::StyleValue::Token { resolved, .. } = value {
        return resolved
            .as_deref()
            .and_then(|v| resolved_value(v, depth + 1));
    }
    Some(value.clone())
}

fn color_of(value: &sm::StyleValue, current: u32) -> Option<u32> {
    if let sm::StyleValue::Color { value, .. } = value {
        return parse_hex(value);
    }
    if let sm::StyleValue::Keyword { value } = value
        && value == "currentcolor"
    {
        return Some(current);
    }
    None
}

/// A `px` / `rem` length (or a unitless zero) in CSS pixels.
fn length_px(value: &sm::StyleValue) -> Option<f32> {
    if let sm::StyleValue::Length { value, unit } = value {
        if matches!(unit, sm::LengthUnit::Px) {
            return Some(*value as f32);
        }
        if matches!(unit, sm::LengthUnit::Rem) {
            return Some((*value * ROOT_FONT_SIZE) as f32);
        }
        return None;
    }
    if let sm::StyleValue::Number { value } = value
        && *value == 0.0
    {
        return Some(0.0);
    }
    None
}

fn radius_of(value: &sm::StyleValue) -> Option<RadiusLength> {
    let sm::StyleValue::Length { unit, .. } = value else {
        return None;
    };
    if let sm::LengthUnit::Percent = unit
        && let sm::StyleValue::Length { value, .. } = value
    {
        return Some(RadiusLength::Percent(*value as f32));
    }
    length_px(value).map(RadiusLength::Px)
}

/// `#rrggbb` or `#rrggbbaa` (the model's canonical sRGB spelling) into `0xRRGGBBAA`.
pub fn parse_hex(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    match hex.len() {
        6 => Some((value << 8) | 0xff),
        8 => Some(value),
        _ => None,
    }
}

/// Canonical `box-shadow` keyword (`<x>px <y>px [<blur>px [<spread>px]] #rrggbb[aa]`
/// layers, comma separated, first on top) into outer layers, farthest first. Inset
/// layers are explicitly unsupported and reported, never faked as outer shadows.
fn parse_box_shadow(text: &str) -> (Vec<Shadow>, Vec<String>) {
    let mut shadows = Vec::new();
    let mut gaps = Vec::new();
    if text.trim() == "none" {
        return (shadows, gaps);
    }
    for layer in text.split(',').rev() {
        let mut lengths = [0.0f32; 4];
        let mut count = 0usize;
        let mut rgba = None;
        let mut inset = false;
        let mut valid = true;
        for part in layer.split_whitespace() {
            if part == "inset" {
                inset = true;
            } else if let Some(color) = parse_hex(part) {
                valid &= rgba.replace(color).is_none();
            } else {
                let value = if part == "0" {
                    Some(0.0)
                } else {
                    part.strip_suffix("px")
                        .and_then(|number| number.parse::<f32>().ok())
                        .filter(|number| number.is_finite())
                };
                match (value, lengths.get_mut(count)) {
                    (Some(value), Some(slot)) => {
                        *slot = value;
                        count += 1;
                    }
                    _ => valid = false,
                }
            }
        }
        if inset {
            gaps.push("inset box-shadow not painted (unsupported)".to_owned());
            continue;
        }
        let Some(rgba) = rgba.filter(|_| valid && count >= 2 && lengths[2] >= 0.0) else {
            gaps.push("unsupported box-shadow layer not painted".to_owned());
            continue;
        };
        shadows.push(Shadow {
            offset_x: lengths[0],
            offset_y: lengths[1],
            blur: lengths[2],
            spread: lengths[3],
            rgba,
        });
    }
    (shadows, gaps)
}

/// SVG elements the serializer passes to the rasterizer unchanged. Text and images need
/// fonts and archived bytes this rasterizer does not have.
fn is_serialized_svg_tag(tag: &str) -> bool {
    dui_layout::is_svg_content_tag(tag) && !matches!(tag, "text" | "tspan" | "textPath" | "image")
}

fn svg_attr_name(name: &str) -> Option<String> {
    Some(match name {
        "className" | "class" | "style" | "key" | "ref" => return None,
        "xlinkHref" => "xlink:href".to_owned(),
        _ if name.starts_with("on") => return None,
        _ => dui_layout::svg_attribute_name(name),
    })
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn css_hex(rgba: u32) -> String {
    if rgba & 0xff == 0xff {
        format!("#{:06x}", rgba >> 8)
    } else {
        format!("#{rgba:08x}")
    }
}

/// Serialize an inline `<svg>` model subtree from literal attributes only. The root's
/// own `width` / `height` are left to the layout box the raster is painted into.
/// The drawing's markup and the styles it cannot show.
fn serialize_svg(
    root: &sm::Element,
    color: u32,
    viewport_width: f64,
) -> Result<(String, Vec<String>), String> {
    #[derive(Default)]
    struct Walk {
        viewport_width: f64,
        issues: Vec<String>,
        /// What `use` elements take from the elements they instantiate.
        instances: dui_layout::SvgInstances,
    }
    fn node(
        node: &sm::Node,
        out: &mut String,
        depth: usize,
        viewport: Option<(f64, f64)>,
        walk: &mut Walk,
    ) -> Result<(), String> {
        if depth > 32 {
            return Err("nesting deeper than the renderer bound".to_owned());
        }
        if let sm::Node::Element(element) = node {
            return element_markup(element, out, depth, viewport, walk);
        }
        let sm::Node::Text(text) = node else {
            return Err("dynamic SVG content".to_owned());
        };
        let blank = text.parts.iter().all(|part| {
            matches!(part, sm::Expr::Literal { value }
                if value.as_str().is_some_and(|t| t.trim().is_empty()))
        });
        if blank {
            Ok(())
        } else {
            Err("SVG text content is not serialized".to_owned())
        }
    }
    fn view_box(element: &sm::Element) -> Option<(f64, f64)> {
        let sm::Expr::Literal {
            value: Value::String(text),
        } = element.props.get("viewBox")?
        else {
            return None;
        };
        let numbers = text
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter_map(|part| part.parse::<f64>().ok())
            .collect::<Vec<_>>();
        match numbers.as_slice() {
            [_, _, width, height] if *width > 0.0 && *height > 0.0 => Some((*width, *height)),
            _ => None,
        }
    }
    fn element_markup(
        element: &sm::Element,
        out: &mut String,
        depth: usize,
        viewport: Option<(f64, f64)>,
        walk: &mut Walk,
    ) -> Result<(), String> {
        let tag = element.tag.as_str();
        if !is_serialized_svg_tag(tag) {
            return Err(format!("element <{tag}> is not serialized"));
        }
        let declarations: Vec<&sm::StyleDeclaration> = element
            .style
            .iter()
            .filter(|declaration| condition_holds(declaration.when.as_ref(), walk.viewport_width))
            // Below the root the rasterizer inherits by itself, and an element a `use`
            // instantiates takes its inherited styles from the `use`.
            .filter(|declaration| {
                depth == 0
                    || declaration.provenance != Some(sm::StyleDeclarationProvenance::Inherited)
            })
            .collect();
        let typed = |property: sm::StyleProperty| {
            declarations
                .iter()
                .rev()
                .find(|declaration| declaration.property == property)
                .map(|declaration| resolved_value(&declaration.value, 0))
        };
        let px = |length: &sm::Length| {
            length_px(&sm::StyleValue::Length {
                value: length.value,
                unit: length.unit,
            })
            .map(f64::from)
        };
        let hidden = matches!(
            typed(sm::StyleProperty::Display),
            Some(Some(sm::StyleValue::Keyword { ref value })) if value == "none"
        );
        // Chrome treats a reference to a hidden resource as missing.
        if depth > 0
            && hidden
            && matches!(
                tag,
                "clipPath"
                    | "mask"
                    | "linearGradient"
                    | "radialGradient"
                    | "pattern"
                    | "filter"
                    | "symbol"
            )
        {
            return Ok(());
        }
        let mut attrs = BTreeMap::new();
        for (name, expr) in &element.props {
            if depth == 0 && matches!(name.as_str(), "width" | "height") {
                continue;
            }
            let Some(attr) = svg_attr_name(name) else {
                continue;
            };
            let sm::Expr::Literal { value } = expr else {
                return Err(format!("attribute {name} is unresolved"));
            };
            let text = match value {
                Value::String(text) => text.clone(),
                Value::Number(number) => number.to_string(),
                Value::Bool(value) => value.to_string(),
                Value::Null | Value::Array(_) | Value::Object(_) => {
                    return Err(format!("attribute {name} is not scalar"));
                }
            };
            attrs.insert(attr, text);
        }
        // The transform: the root's belongs to its CSS box, which the card does not
        // transform; inside the drawing it composes with its origin in user space.
        let transform = typed(sm::StyleProperty::Transform);
        if depth == 0 {
            attrs.remove("transform");
            attrs.remove("transform-origin");
            if transform.is_some() {
                walk.issues
                    .push("the outermost drawing's transform is not painted".to_owned());
            }
        } else if let Some(transform) = transform {
            let name = match tag {
                "linearGradient" | "radialGradient" => "gradientTransform",
                "pattern" => "patternTransform",
                _ => "transform",
            };
            attrs.remove(name);
            attrs.remove("transform-origin");
            let origin_x = typed(sm::StyleProperty::TransformOriginX).flatten();
            let origin_y = typed(sm::StyleProperty::TransformOriginY).flatten();
            let reference_box = typed(sm::StyleProperty::TransformReferenceBox).flatten();
            match transform.and_then(|transform| {
                dui_layout::svg_transform(
                    tag,
                    dui_layout::SvgTransformInput {
                        transform: Some(&transform),
                        origin_x: origin_x.as_ref(),
                        origin_y: origin_y.as_ref(),
                        reference_box: reference_box.as_ref(),
                        viewport,
                        object_box: None,
                    },
                    px,
                )
            }) {
                Some(dui_layout::SvgStyle::Attribute(name, text)) => {
                    attrs.insert(name.to_owned(), text);
                }
                Some(dui_layout::SvgStyle::Unsupported(reason)) => {
                    walk.issues.push(format!("transform: {reason}"));
                }
                Some(dui_layout::SvgStyle::Inert) => {}
                None => walk.issues.push("transform: unresolved".to_owned()),
            }
        }
        // Typed winners replace authored attributes. The box path already paints the
        // root's opacity.
        for declaration in &declarations {
            if depth == 0 && declaration.property == sm::StyleProperty::Opacity {
                attrs.remove("opacity");
                continue;
            }
            // The layout box places, sizes and shows the outermost drawing.
            if depth == 0
                && matches!(
                    declaration.property,
                    sm::StyleProperty::Width
                        | sm::StyleProperty::Height
                        | sm::StyleProperty::ShapeX
                        | sm::StyleProperty::ShapeY
                        | sm::StyleProperty::Display
                        | sm::StyleProperty::Visibility
                )
            {
                continue;
            }
            let Some(value) = resolved_value(&declaration.value, 0) else {
                if dui_layout::only_affects_vectors(declaration.property) {
                    walk.issues
                        .push(format!("{:?}: unresolved", declaration.property));
                }
                continue;
            };
            match dui_layout::svg_style(tag, declaration.property, &value, px) {
                Some(dui_layout::SvgStyle::Attribute(name, text)) => {
                    attrs.insert(name.to_owned(), text);
                }
                Some(dui_layout::SvgStyle::Unsupported(reason)) => {
                    walk.issues
                        .push(format!("{:?}: {reason}", declaration.property));
                }
                Some(dui_layout::SvgStyle::Inert) | None => {}
            }
        }
        let mut instance_issues = Vec::new();
        let wrapper = if depth > 0 {
            walk.instances
                .element(tag, &mut attrs, &mut instance_issues)
        } else {
            None
        };
        walk.issues.extend(
            instance_issues
                .into_iter()
                .map(|(property, reason)| format!("{property}: {reason}")),
        );
        if let Some(group) = &wrapper {
            out.push_str("<g");
            for (name, text) in group {
                out.push_str(&format!(" {name}=\"{}\"", xml_escape(text)));
            }
            out.push('>');
        }
        if depth > 0 && matches!(tag, "svg" | "symbol" | "marker") {
            let axis = |property| match typed(property) {
                Some(Some(sm::StyleValue::Keyword { value })) => Some(value),
                _ => None,
            };
            if let (Some(x), Some(y)) = (
                axis(sm::StyleProperty::OverflowX),
                axis(sm::StyleProperty::OverflowY),
            ) {
                let visible = x == "visible" && y == "visible";
                attrs.insert(
                    "overflow".to_owned(),
                    if visible { "visible" } else { "hidden" }.to_owned(),
                );
            }
        }
        out.push('<');
        out.push_str(tag);
        if depth == 0 {
            out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
            out.push_str(" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
        }
        for (attr, text) in attrs {
            out.push(' ');
            out.push_str(&attr);
            out.push_str("=\"");
            out.push_str(&xml_escape(&text));
            out.push('"');
        }
        let close = if wrapper.is_some() { "</g>" } else { "" };
        if element.children.is_empty() {
            out.push_str("/>");
            out.push_str(close);
            return Ok(());
        }
        out.push('>');
        let viewport = match tag {
            "svg" => view_box(element).or(if depth == 0 { None } else { viewport }),
            "symbol" => view_box(element),
            _ => viewport,
        };
        for child in &element.children {
            node(child, out, depth + 1, viewport, walk)?;
        }
        out.push_str("</");
        out.push_str(tag);
        out.push('>');
        out.push_str(close);
        Ok(())
    }
    let mut out = String::new();
    let mut walk = Walk {
        viewport_width,
        ..Walk::default()
    };
    element_markup(root, &mut out, 0, None, &mut walk)?;
    // A `use` came before what it takes from its target was known.
    if walk.instances.needs_second_pass() {
        out.clear();
        walk.issues.clear();
        walk.instances.restart();
        element_markup(root, &mut out, 0, None, &mut walk)?;
    }
    if out.contains("currentColor") {
        out = out.replace("currentColor", &css_hex(color));
    }
    Ok((out, walk.issues))
}

/// Rasterize serialized SVG markup at `width` x `height` layout pixels (times
/// [`SVG_RASTER_SCALE`]), honouring the SVG's own `viewBox` / `preserveAspectRatio`.
fn rasterize_svg(markup: &str, width: f32, height: f32) -> Option<Raster> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let sized = markup.replacen(
        "<svg ",
        &format!("<svg width=\"{width}\" height=\"{height}\" "),
        1,
    );
    let tree = resvg::usvg::Tree::from_str(&sized, &resvg::usvg::Options::default()).ok()?;
    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 {
        return None;
    }
    let pixel_width = (size.width() * SVG_RASTER_SCALE).ceil().max(1.0) as u32;
    let pixel_height = (size.height() * SVG_RASTER_SCALE).ceil().max(1.0) as u32;
    if pixel_width > MAX_SVG_EDGE || pixel_height > MAX_SVG_EDGE {
        return None;
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pixel_width, pixel_height)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(SVG_RASTER_SCALE, SVG_RASTER_SCALE),
        &mut pixmap.as_mut(),
    );
    let mut data = pixmap.take();
    // tiny-skia is premultiplied RGBA; GPUI sprites take straight-alpha BGRA.
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for channel in pixel.iter_mut().take(3) {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
        pixel.swap(0, 2);
    }
    raster_from_bgra(pixel_width, pixel_height, data)
}

fn raster_from_bgra(width: u32, height: u32, data: Vec<u8>) -> Option<Raster> {
    let buffer = image::RgbaImage::from_raw(width, height, data)?;
    Some(Raster {
        width,
        height,
        image: Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
            buffer
        )])),
    })
}

/// `raster` with `opacity` folded into its alpha channel, built once per card so the
/// painter never re-encodes images per frame.
fn raster_with_opacity(raster: &Raster, opacity: f32) -> Option<Raster> {
    if opacity >= 1.0 {
        return Some(raster.clone());
    }
    let mut data = raster.image.as_bytes(0)?.to_vec();
    for alpha in data.iter_mut().skip(3).step_by(4) {
        *alpha = (f32::from(*alpha) * opacity).round() as u8;
    }
    raster_from_bgra(raster.width, raster.height, data)
}

/// Decode an `<img>` `data:` URL carried by the model. Other sources are not archived
/// with the run, so they are reported rather than fetched.
fn decode_data_image(src: &str) -> Result<Raster, String> {
    let Some(rest) = src.strip_prefix("data:") else {
        return Err("source bytes are not archived with the run".to_owned());
    };
    let Some((meta, payload)) = rest.split_once(',') else {
        return Err("malformed data URL".to_owned());
    };
    if !meta.ends_with(";base64") {
        if meta.starts_with("image/svg+xml") {
            return Err("non-base64 SVG data URL".to_owned());
        }
        return Err("non-base64 data URL".to_owned());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload.trim())
        .map_err(|_| "invalid base64 data URL".to_owned())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err("image exceeds the decode bound".to_owned());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "unknown image format".to_owned())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|_| "image format not decoded".to_owned())?;
    let mut rgba = decoded.into_rgba8();
    let (width, height) = rgba.dimensions();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    raster_from_bgra(width, height, rgba.into_raw()).ok_or_else(|| "empty image".to_owned())
}

fn with_opacity(rgba: u32, opacity: f32) -> u32 {
    if opacity >= 1.0 {
        return rgba;
    }
    let alpha = ((rgba & 0xff) as f32 * opacity).round() as u32;
    (rgba & 0xffff_ff00) | alpha.min(0xff)
}

fn used_radii(radii: &[Option<RadiusLength>; 4], width: f32, height: f32) -> Radii {
    let shortest = width.min(height).max(0.0);
    radii.map(|radius| match radius {
        Some(RadiusLength::Px(value)) => value.clamp(0.0, shortest / 2.0),
        // An elliptical percentage radius is drawn circular on the shorter side.
        Some(RadiusLength::Percent(value)) => (shortest * value / 100.0).clamp(0.0, shortest / 2.0),
        None => 0.0,
    })
}

/// Inner radii after insetting a rounded box by side widths (CSS Backgrounds 3 §5.2).
fn inset_radii(radii: Radii, widths: [f32; 4]) -> Radii {
    let [top, right, bottom, left] = widths;
    [
        (radii[0] - top.max(left)).max(0.0),
        (radii[1] - top.max(right)).max(0.0),
        (radii[2] - bottom.max(right)).max(0.0),
        (radii[3] - bottom.max(left)).max(0.0),
    ]
}

fn rect_of(node: &BoxNode) -> Rect {
    Rect {
        x: node.x as f32,
        y: node.y as f32,
        width: node.width.max(0.0) as f32,
        height: node.height.max(0.0) as f32,
    }
}

fn border_widths(node: &BoxNode) -> [f32; 4] {
    let border = node.border;
    [border.top, border.right, border.bottom, border.left].map(|w| w.max(0.0) as f32)
}

/// Fit replaced content of `intrinsic` size into `area` per `object-fit`, aligned by
/// `object-position` fractions.
fn fitted_rect(area: Rect, intrinsic: (f32, f32), fit: Fit, position: (f32, f32)) -> Rect {
    let (w, h) = intrinsic;
    if w <= 0.0 || h <= 0.0 || area.is_empty() {
        return area;
    }
    let contain = (area.width / w).min(area.height / h);
    let (width, height) = match fit {
        Fit::Fill => (area.width, area.height),
        Fit::Contain => (w * contain, h * contain),
        Fit::Cover => {
            let cover = (area.width / w).max(area.height / h);
            (w * cover, h * cover)
        }
        Fit::None => (w, h),
        Fit::ScaleDown => {
            let factor = contain.min(1.0);
            (w * factor, h * factor)
        }
    };
    Rect {
        x: area.x + (area.width - width) * position.0,
        y: area.y + (area.height - height) * position.1,
        width,
        height,
    }
}

struct Emitter<'a> {
    styles: &'a mut StyleIndex,
    unresolved_boxes: usize,
}

impl Emitter<'_> {
    /// Painter order per box, matching the shared GPUI painter: outer shadows, fills,
    /// border, replaced content, then (inside any `overflow` clip) text, inline
    /// ellipses and children by `z-index`, and finally the outline.
    fn emit_box(
        &mut self,
        node: &BoxNode,
        inherited_color: u32,
        inherited_opacity: f32,
        ops: &mut Vec<PaintOp>,
    ) {
        if !node.unresolved.is_empty() {
            self.unresolved_boxes += 1;
        }
        let paint = self.styles.nodes.get(&node.id).cloned();
        let paint = paint.as_ref();
        let opacity = inherited_opacity * paint.map_or(1.0, |p| p.opacity);
        let color = paint.map_or(inherited_color, |p| p.color);
        let rect = rect_of(node);
        if node.kind == "placeholder" {
            let reason = node
                .text_lines
                .first()
                .map(|line| line.text.clone())
                .unwrap_or_default();
            ops.push(PaintOp::Placeholder { rect, reason });
            return;
        }
        if opacity <= 0.0 {
            return;
        }
        let element = node.kind != "text";
        let radii = paint.map_or([0.0; 4], |p| used_radii(&p.radii, rect.width, rect.height));
        let widths = border_widths(node);

        if element && let Some(paint) = paint {
            let shadows: Vec<Shadow> = paint
                .shadows
                .iter()
                .map(|shadow| Shadow {
                    rgba: with_opacity(shadow.rgba, opacity),
                    ..*shadow
                })
                .filter(|shadow| shadow.rgba & 0xff != 0)
                .collect();
            if !shadows.is_empty() && !rect.is_empty() {
                ops.push(PaintOp::Shadow {
                    rect,
                    radii,
                    shadows,
                });
            }
            for fill in &paint.fills {
                if fill & 0xff != 0 && !rect.is_empty() {
                    ops.push(PaintOp::Fill {
                        rect,
                        rgba: with_opacity(*fill, opacity),
                        radii,
                    });
                }
            }
            let sides: [Stroke; 4] = std::array::from_fn(|index| {
                let side = paint.sides[index];
                match side.style {
                    Some(style) if widths[index] > 0.0 && side.rgba & 0xff != 0 => Stroke {
                        width: widths[index],
                        rgba: with_opacity(side.rgba, opacity),
                        style,
                    },
                    _ => Stroke {
                        width: 0.0,
                        rgba: 0,
                        style: StrokeStyle::Solid,
                    },
                }
            });
            if sides.iter().any(|side| side.width > 0.0) {
                ops.push(PaintOp::Border { rect, radii, sides });
            }
            if let Some(replaced) = &paint.replaced {
                self.emit_replaced(node, rect, radii, widths, paint, replaced, opacity, ops);
            }
        }

        let mut contents = Vec::new();
        for line in &node.text_lines {
            if line.text.is_empty() {
                continue;
            }
            let owner = line
                .node_id
                .as_deref()
                .and_then(|id| self.styles.nodes.get(id))
                .or(paint);
            let ink = owner.map_or(color, |p| p.color);
            if let Some(symbol) = &line.marker_symbol {
                if symbol.width > 0.0 && symbol.height > 0.0 {
                    contents.push(PaintOp::Marker {
                        rect: Rect {
                            x: (node.x + symbol.x) as f32,
                            y: (node.y + symbol.y) as f32,
                            width: symbol.width as f32,
                            height: symbol.height as f32,
                        },
                        kind: symbol.kind.clone(),
                        rgba: with_opacity(ink, opacity),
                    });
                }
                continue;
            }
            if line.text.trim().is_empty() {
                continue;
            }
            contents.push(text_op(node, line, owner, ink, opacity));
        }
        // Current layouts emit the measured ellipsis in `text_lines` too; anchor-only
        // trees still need the glyph at the supplied baseline.
        for anchor in &node.inline_ellipses {
            let present = node.text_lines.iter().any(|line| {
                line.text == "…"
                    && line.line == anchor.line
                    && line.x == anchor.x
                    && line.baseline == anchor.baseline
            });
            if present {
                continue;
            }
            let fragment = dui_layout::TextLineFragment {
                line: anchor.line,
                text: "…".to_owned(),
                node_id: None,
                list_marker: false,
                right_to_left: false,
                marker_symbol: None,
                turn: None,
                squeeze: None,
                x: anchor.x,
                y: anchor.y,
                width: anchor.available,
                height: anchor.height,
                baseline: anchor.baseline,
                style: anchor.style.clone(),
            };
            contents.push(text_op(node, &fragment, paint, color, opacity));
        }
        let mut children: Vec<&BoxNode> = node.children.iter().collect();
        children.sort_by_key(|child| self.styles.nodes.get(&child.id).map_or(0, |p| p.z_index));
        for child in children {
            self.emit_box(child, color, opacity, &mut contents);
        }

        match paint.filter(|p| element && (p.clip_x || p.clip_y)) {
            Some(clip) if !contents.is_empty() => {
                // Clip to the padding box; an unclipped axis stays unbounded.
                const UNBOUNDED: f32 = 1.0e7;
                let mut area = rect.inset(widths[0], widths[1], widths[2], widths[3]);
                if !clip.clip_x {
                    area.x = -UNBOUNDED;
                    area.width = 2.0 * UNBOUNDED;
                }
                if !clip.clip_y {
                    area.y = -UNBOUNDED;
                    area.height = 2.0 * UNBOUNDED;
                }
                let clip_radii = if clip.clip_x && clip.clip_y {
                    inset_radii(radii, widths)
                } else {
                    [0.0; 4]
                };
                ops.push(PaintOp::Clip {
                    rect: area,
                    radii: clip_radii,
                    ops: contents,
                });
            }
            _ => ops.append(&mut contents),
        }

        if element
            && let Some(outline) = paint.and_then(|p| p.outline.as_ref())
            && outline.rgba & 0xff != 0
        {
            let expansion = outline.width + outline.offset;
            let outer = rect.dilate(expansion);
            if !outer.is_empty() {
                let shortest = outer.width.min(outer.height) / 2.0;
                let outer_radii = radii.map(|r| {
                    if r > 0.0 {
                        (r + expansion).clamp(0.0, shortest)
                    } else {
                        0.0
                    }
                });
                ops.push(PaintOp::Outline {
                    rect: outer,
                    radii: outer_radii,
                    stroke: Stroke {
                        width: outline.width,
                        rgba: with_opacity(outline.rgba, opacity),
                        style: outline.style,
                    },
                });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_replaced(
        &mut self,
        node: &BoxNode,
        rect: Rect,
        radii: Radii,
        widths: [f32; 4],
        paint: &NodePaint,
        replaced: &Replaced,
        opacity: f32,
        ops: &mut Vec<PaintOp>,
    ) {
        let padding = node.padding;
        let area = rect
            .inset(widths[0], widths[1], widths[2], widths[3])
            .inset(
                padding.top.max(0.0) as f32,
                padding.right.max(0.0) as f32,
                padding.bottom.max(0.0) as f32,
                padding.left.max(0.0) as f32,
            );
        if area.is_empty() {
            return;
        }
        let content_radii = inset_radii(
            inset_radii(radii, widths),
            [padding.top, padding.right, padding.bottom, padding.left].map(|w| w.max(0.0) as f32),
        );
        match replaced {
            Replaced::Svg(markup) => {
                let Some(raster) = rasterize_svg(markup, area.width, area.height)
                    .and_then(|raster| raster_with_opacity(&raster, opacity))
                else {
                    self.styles
                        .gap("inline SVG not painted: rasterization failed".to_owned());
                    return;
                };
                ops.push(PaintOp::Image {
                    rect: area,
                    draw: area,
                    radii: content_radii,
                    kind: ImageKind::Svg {
                        markup: markup.clone(),
                    },
                    raster,
                    opacity,
                });
            }
            Replaced::Bitmap(raster) => {
                let Some(raster) = raster_with_opacity(raster, opacity) else {
                    return;
                };
                let draw = fitted_rect(
                    area,
                    (raster.width as f32, raster.height as f32),
                    paint.fit,
                    paint.position,
                );
                ops.push(PaintOp::Image {
                    rect: area,
                    draw,
                    radii: content_radii,
                    kind: ImageKind::Bitmap,
                    raster,
                    opacity,
                });
            }
        }
    }
}

fn text_op(
    node: &BoxNode,
    line: &dui_layout::TextLineFragment,
    owner: Option<&NodePaint>,
    ink: u32,
    opacity: f32,
) -> PaintOp {
    let decoration = owner.map_or(Decoration::default(), |p| p.decoration);
    let decoration_rgba = owner.and_then(|p| p.decoration_rgba).unwrap_or(ink);
    PaintOp::Text {
        x: (node.x + line.x) as f32,
        y: (node.y + line.y) as f32,
        width: line.width as f32,
        height: line.height as f32,
        baseline: (node.y + line.baseline) as f32,
        text: line.text.clone(),
        font_family: line.style.font.family.clone(),
        font_size: line.style.font.size.max(0.0) as f32,
        font_weight: line.style.font.weight as f32,
        italic: line.style.font.italic,
        rgba: with_opacity(ink, opacity),
        decoration,
        decoration_rgba: with_opacity(decoration_rgba, opacity),
        text_shadows: owner
            .and_then(|p| p.text_shadows.as_deref())
            .unwrap_or_default()
            .iter()
            .map(|layer| crate::text_shadow::Layer {
                color: Some(with_opacity(layer.color.unwrap_or(ink), opacity)),
                ..*layer
            })
            .collect(),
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

    fn model(doc: &Value) -> SourceModel {
        SourceModel::from_json(&doc.to_string()).expect("valid model")
    }

    fn write_run(dir: &Path, model: &Value) {
        fs::write(
            dir.join("report.json"),
            json!({"sourceModel": DEFAULT_MODEL_FILE}).to_string(),
        )
        .expect("test fixture");
        fs::write(dir.join(DEFAULT_MODEL_FILE), model.to_string()).expect("test fixture");
    }

    fn painted(card: CardModel) -> Arc<CardPaint> {
        match card {
            CardModel::Painted(paint) => paint,
            CardModel::Unrenderable(reason) => panic!("unrenderable: {reason}"),
        }
    }

    fn texts(paint: &CardPaint) -> Vec<String> {
        paint
            .flat_ops()
            .into_iter()
            .filter_map(|op| {
                if let PaintOp::Text { text, .. } = op {
                    Some(text.clone())
                } else {
                    None
                }
            })
            .collect()
    }

    fn layout(model: &SourceModel, component: &str, width: f64) -> dui_layout::BoxTree {
        layout_model(
            model,
            &LayoutInput {
                component: component.into(),
                width,
                height: 844.0,
                root_font_size: None,
                font_scale: None,
                zoom: None,
                color_scheme: Some("light".into()),
            },
            &mut DeterministicTextMeasurer::default(),
        )
        .expect("test fixture")
    }

    fn find_box<'a>(node: &'a BoxNode, id: &str) -> Option<&'a BoxNode> {
        if node.id == id {
            return Some(node);
        }
        node.children.iter().find_map(|child| find_box(child, id))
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
        let ModelLoad::Loaded(model) = run.source else {
            panic!("expected a loaded model");
        };
        assert_eq!(model.screens.len(), 1);
        assert!(find_model_screen(&model, "other-id", "/").is_some());
        assert!(find_model_screen(&model, "screen-home", "/nope").is_some());
        assert!(find_model_screen(&model, "other-id", "/nope").is_none());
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
        assert!(matches!(run.source, ModelLoad::Loaded(_)));
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert_eq!(paint.origin, ModelOrigin::Expanded);
        let texts = texts(&paint);
        assert!(texts.contains(&"Expanded nav".to_owned()), "{texts:?}");
        assert!(texts.contains(&"Expanded card".to_owned()), "{texts:?}");
        assert!(!texts.contains(&"From source".to_owned()));
        assert!(paint.unverified.is_empty(), "{:?}", paint.unverified);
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
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert_eq!(paint.origin, ModelOrigin::Source);
        assert_eq!(texts(&paint), vec!["Continue".to_owned()]);
    }

    #[test]
    fn source_model_paints_screens_the_expanded_model_does_not_carry() {
        let mut expanded = expanded_model();
        expanded["screens"][0]["id"] = json!("screen-other");
        expanded["screens"][0]["route"] = json!("/other");
        let run = RunModel {
            expanded: ModelLoad::Loaded(Arc::new(model(&expanded))),
            source: ModelLoad::Loaded(Arc::new(model(&sample_model(vec![button()])))),
        };
        let home = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert_eq!(home.origin, ModelOrigin::Source);
        let other = painted(card_for_screen(&run, "screen-other", "/other", 390, 844));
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
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run.expanded, ModelLoad::Invalid(_)));
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert_eq!(paint.origin, ModelOrigin::Source);
        assert!(
            paint.unverified[0].starts_with("invalid expanded model"),
            "{:?}",
            paint.unverified
        );
        // Without a source model, the invalid expanded model is the reason.
        let run = RunModel {
            expanded: run.expanded,
            source: ModelLoad::Missing,
        };
        let CardModel::Unrenderable(reason) = card_for_screen(&run, "s", "/", 390, 844) else {
            panic!("an invalid expanded model must not paint");
        };
        assert!(reason.starts_with("invalid expanded model"), "{reason}");
    }

    #[test]
    fn multi_component_screen_paints_from_the_expanded_model_only() {
        // The unexpanded source model cannot lay the instance root out.
        let source = RunModel::source_only(model(&instance_source_model()));
        let source_card = card_for_screen(&source, "screen-home", "/", 390, 844);
        match &source_card {
            CardModel::Unrenderable(reason) => {
                assert!(reason.contains("layout failed"), "{reason}");
            }
            CardModel::Painted(paint) => {
                assert!(
                    paint.unverified.iter().any(|gap| gap.contains("instance")),
                    "{:?}",
                    paint.unverified
                );
            }
        }
        let run = RunModel {
            expanded: ModelLoad::Loaded(Arc::new(model(&expanded_model()))),
            source: ModelLoad::Loaded(Arc::new(model(&instance_source_model()))),
        };
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert!(
            !paint
                .unverified
                .iter()
                .any(|gap| gap.contains("no layout nodes")),
            "{:?}",
            paint.unverified
        );
        assert_eq!(
            texts(&paint),
            vec!["Expanded nav".to_owned(), "Expanded card".to_owned()]
        );
    }

    #[test]
    fn multi_root_fragment_screens_paint_every_root() {
        let roots = vec![
            element(
                "skip",
                "a",
                vec![
                    decl("position", keyword("absolute")),
                    decl("top", px_len(-40.0)),
                ],
                vec![text("t-skip", "Skip to content")],
            ),
            element(
                "header",
                "header",
                vec![
                    decl("height", px_len(56.0)),
                    decl("background", color("#0f172a")),
                    decl("color", color("#f8fafc")),
                ],
                vec![text("t-header", "Header")],
            ),
            element(
                "main",
                "main",
                vec![decl("height", px_len(300.0))],
                vec![text("t-main", "Main content")],
            ),
            element(
                "footer",
                "footer",
                vec![decl("height", px_len(40.0))],
                vec![text("t-footer", "Footer")],
            ),
        ];
        let doc = model_doc(
            "Page",
            vec![component(
                "Page",
                json!({"kind": "fragment", "id": "page-root", "children": roots, "location": loc()}),
            )],
        );
        let model = model(&doc);
        let run = RunModel {
            expanded: ModelLoad::Loaded(Arc::new(model.clone())),
            source: ModelLoad::Missing,
        };
        let paint = painted(card_for_screen(&run, "screen-home", "/", 1440, 920));
        let texts = texts(&paint);
        for expected in ["Header", "Main content", "Footer"] {
            assert!(texts.contains(&expected.to_owned()), "{texts:?}");
        }
        assert!(
            !paint
                .unverified
                .iter()
                .any(|gap| gap.contains("fragment root")),
            "{:?}",
            paint.unverified
        );
        // Each root is painted at its dui-layout box: header above main above footer.
        let tree = layout(&model, "Page", 1440.0);
        let header = find_box(&tree.root, "header").expect("test fixture");
        let main = find_box(&tree.root, "main").expect("test fixture");
        let footer = find_box(&tree.root, "footer").expect("test fixture");
        assert!(header.y < main.y && main.y < footer.y);
        assert!(paint.flat_ops().iter().any(|op| matches!(
            op,
            PaintOp::Fill { rect, rgba: 0x0f172aff, .. } if *rect == rect_of(header)
        )));
    }

    #[test]
    fn invalid_model_is_reported_not_painted() {
        let dir = tempfile::tempdir().expect("test fixture");
        fs::write(dir.path().join(DEFAULT_MODEL_FILE), r#"{"files": []}"#).expect("test fixture");
        let run = load_run_model(Some(dir.path()));
        assert!(matches!(run.source, ModelLoad::Invalid(_)), "{run:?}");
        let CardModel::Unrenderable(reason) = card_for_screen(&run, "s", "/", 390, 844) else {
            panic!("invalid model must not paint");
        };
        assert!(reason.starts_with("invalid source model"), "{reason}");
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
        assert!(matches!(run.source, ModelLoad::Missing));
        assert!(matches!(run.expanded, ModelLoad::Missing));
        assert_eq!(
            card_for_screen(&run, "s", "/", 1280, 800),
            CardModel::Unrenderable("no source model archived for this run".to_owned())
        );
        let none = load_run_model(None);
        assert!(matches!(none.source, ModelLoad::Missing));
        assert!(matches!(none.expanded, ModelLoad::Missing));
    }

    #[test]
    fn unmatched_screen_is_unrenderable() {
        let run = RunModel::source_only(model(&sample_model(vec![])));
        let CardModel::Unrenderable(reason) = card_for_screen(&run, "x", "/settings", 390, 844)
        else {
            panic!("no matching model screen must not paint");
        };
        assert_eq!(reason, "source model has no screen for /settings");
    }

    #[test]
    fn paints_boxes_fills_borders_radii_and_text_at_layout_coordinates() {
        let model = model(&sample_model(vec![button()]));
        let run = RunModel::source_only(model.clone());
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert_eq!(paint.viewport_width, 390.0);
        assert_eq!(paint.viewport_height, 844.0);
        assert!(paint.unverified.is_empty(), "{:?}", paint.unverified);

        // The same geometry dui-layout reports, unmodified.
        let tree = layout(&model, "Home", 390.0);
        let cta = &tree.root.children[0];
        assert_eq!(cta.id, "cta");

        let PaintOp::Fill { rect, rgba, radii } = &paint.ops[0] else {
            panic!("root fill first: {:?}", paint.ops[0]);
        };
        assert_eq!(*rgba, 0x112233ff);
        assert_eq!(*radii, [0.0; 4]);
        assert_eq!(*rect, rect_of(&tree.root));
        assert!(rect.height >= 200.0);

        let (border_rect, radii, sides) = paint
            .ops
            .iter()
            .find_map(|op| {
                if let PaintOp::Border { rect, radii, sides } = op {
                    Some((*rect, *radii, *sides))
                } else {
                    None
                }
            })
            .expect("button border");
        assert_eq!(border_rect, rect_of(cta));
        assert_eq!((border_rect.x, border_rect.y), (12.0, 10.0));
        assert_eq!(radii, [8.0; 4]);
        for side in sides {
            assert_eq!(
                side,
                Stroke {
                    width: 2.0,
                    rgba: 0xff0000ff,
                    style: StrokeStyle::Solid
                }
            );
        }

        let text = paint
            .ops
            .iter()
            .find_map(|op| {
                if let PaintOp::Text { text, x, rgba, .. } = op {
                    Some((text.clone(), *x, *rgba))
                } else {
                    None
                }
            })
            .expect("label text");
        assert_eq!(text.0, "Continue");
        assert!(text.1 >= cta.x as f32);
        // Inherited from the root element's color.
        assert_eq!(text.2, 0xfafafaff);

        // The box's border is painted before its content (shared painter order).
        let text_idx = paint
            .ops
            .iter()
            .position(|op| matches!(op, PaintOp::Text { .. }));
        let border_idx = paint
            .ops
            .iter()
            .position(|op| matches!(op, PaintOp::Border { .. }));
        assert!(border_idx < text_idx);
    }

    #[test]
    fn layout_is_deterministic_and_width_dependent() {
        let run = RunModel::source_only(model(&sample_model(vec![button()])));
        let a = painted(card_for_screen(&run, "screen-home", "/", 1280, 800));
        let b = painted(card_for_screen(&run, "screen-home", "/", 1280, 800));
        assert_eq!(a, b);
        let narrow = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        let PaintOp::Fill { rect, .. } = &a.ops[0] else {
            panic!()
        };
        let PaintOp::Fill { rect: n, .. } = &narrow.ops[0] else {
            panic!()
        };
        // The root follows the viewport width exactly.
        assert_eq!(rect.width - n.width, 1280.0 - 390.0);
    }

    #[test]
    fn dynamic_nodes_keep_the_card_unverified() {
        let instance = json!({
            "kind": "instance",
            "id": "inst",
            "component": "Badge",
            "location": loc()
        });
        let mut doc = sample_model(vec![button(), instance]);
        doc["components"]
            .as_array_mut()
            .expect("test fixture")
            .insert(
                0,
                component("Badge", element("badge", "span", vec![], vec![])),
            );
        let run = RunModel::source_only(model(&doc));
        let paint = painted(card_for_screen(&run, "screen-home", "/", 390, 844));
        assert!(
            paint
                .unverified
                .iter()
                .any(|gap| gap.contains("1 instance")),
            "{:?}",
            paint.unverified
        );
    }

    #[test]
    fn hex_colours_and_opacity() {
        assert_eq!(parse_hex("#0a0b0c"), Some(0x0a0b0cff));
        assert_eq!(parse_hex("#0a0b0c80"), Some(0x0a0b0c80));
        assert_eq!(parse_hex("red"), None);
        assert_eq!(with_opacity(0x112233ff, 0.5), 0x11223380);
    }

    /// Paint a single styled box inside the sample root and return its paint and box.
    fn paint_single(child: Value) -> (Arc<CardPaint>, BoxNode) {
        let id = child["id"].as_str().expect("test fixture").to_owned();
        let model = model(&sample_model(vec![child]));
        let tree = layout(&model, "Home", 390.0);
        let node = find_box(&tree.root, &id).expect("test fixture").clone();
        let paint = painted(paint_component(
            &model,
            "Home",
            390,
            844,
            ModelOrigin::Expanded,
        ));
        (paint, node)
    }

    #[test]
    fn empty_fill_layers_keep_the_background_colour() {
        let (paint, node) = paint_single(element(
            "header",
            "header",
            vec![
                decl("height", px_len(40.0)),
                decl("background", color("#0f172a")),
                decl("fillLayers", json!({"kind": "fillLayers", "layers": []})),
            ],
            vec![],
        ));
        assert!(paint.flat_ops().iter().any(|op| matches!(
            op,
            PaintOp::Fill { rect, rgba: 0x0f172aff, .. } if *rect == rect_of(&node)
        )));
    }

    #[test]
    fn per_side_borders_keep_their_own_width_colour_and_pattern() {
        let (paint, node) = paint_single(element(
            "box",
            "div",
            vec![
                decl("width", px_len(100.0)),
                decl("height", px_len(50.0)),
                decl("borderTopWidth", px_len(1.0)),
                decl("borderRightWidth", px_len(2.0)),
                decl("borderBottomWidth", px_len(3.0)),
                decl("borderLeftWidth", px_len(4.0)),
                decl("borderTopStyle", keyword("solid")),
                decl("borderRightStyle", keyword("dashed")),
                decl("borderBottomStyle", keyword("dotted")),
                decl("borderLeftStyle", keyword("double")),
                decl("borderTopColor", color("#ff0000")),
                decl("borderRightColor", color("#00ff00")),
                decl("borderBottomColor", color("#0000ff")),
            ],
            vec![],
        ));
        let PaintOp::Border { rect, sides, .. } = paint
            .flat_ops()
            .into_iter()
            .find(|op| matches!(op, PaintOp::Border { .. }))
            .expect("border")
        else {
            unreachable!()
        };
        assert_eq!(*rect, rect_of(&node));
        assert_eq!(
            node.border,
            dui_layout::EdgeSizes {
                top: 1.0,
                right: 2.0,
                bottom: 3.0,
                left: 4.0
            }
        );
        assert_eq!(
            sides[0],
            Stroke {
                width: 1.0,
                rgba: 0xff0000ff,
                style: StrokeStyle::Solid
            }
        );
        assert_eq!(
            sides[1],
            Stroke {
                width: 2.0,
                rgba: 0x00ff00ff,
                style: StrokeStyle::Dashed
            }
        );
        assert_eq!(
            sides[2],
            Stroke {
                width: 3.0,
                rgba: 0x0000ffff,
                style: StrokeStyle::Dotted
            }
        );
        // `double` is not drawn and is reported, never approximated.
        assert_eq!(sides[3].width, 0.0);
        assert!(
            paint
                .unverified
                .iter()
                .any(|gap| gap == "border-style double not painted"),
            "{:?}",
            paint.unverified
        );
    }

    #[test]
    fn undeclared_border_style_paints_no_ring() {
        let (paint, _) = paint_single(element(
            "box",
            "div",
            vec![
                decl("height", px_len(20.0)),
                decl("borderWidth", px_len(2.0)),
                decl("borderColor", color("#ff0000")),
            ],
            vec![],
        ));
        assert!(
            !paint
                .flat_ops()
                .iter()
                .any(|op| matches!(op, PaintOp::Border { .. }))
        );
    }

    #[test]
    fn expanded_var_box_shadows_use_the_canonical_hex_grammar() {
        // `dui-expand` output for `box-shadow: var(--shadow-a), var(--shadow-b)` with
        // `--shadow-a: 0 0 #0000` and `--shadow-b: 1px 2px 3px 4px #336699`.
        assert_eq!(
            parse_box_shadow("0px 0px #00000000, 1px 2px 3px 4px #336699"),
            (
                vec![
                    Shadow {
                        offset_x: 1.0,
                        offset_y: 2.0,
                        blur: 3.0,
                        spread: 4.0,
                        rgba: 0x336699ff
                    },
                    Shadow {
                        offset_x: 0.0,
                        offset_y: 0.0,
                        blur: 0.0,
                        spread: 0.0,
                        rgba: 0x00000000
                    },
                ],
                vec![]
            )
        );
        // A non-canonical functional colour is reported, never guessed into a shadow.
        let (shadows, gaps) = parse_box_shadow("rgb(51,102,153) 1px 2px 3px 4px");
        assert!(shadows.is_empty());
        assert!(!gaps.is_empty());
        assert!(
            gaps.iter()
                .all(|gap| gap == "unsupported box-shadow layer not painted")
        );
    }

    #[test]
    fn text_runs_use_dui_layout_transformed_text_and_line_boxes() {
        // `textTransform` changes shaping width, so `dui-layout` applies it before
        // measuring; the painter must paint the laid-out fragment text, never re-transform
        // or re-measure it. `lineHeight` sizes the line box and places the baseline.
        let (paint, node) = paint_single(element(
            "label",
            "div",
            vec![
                decl("width", px_len(300.0)),
                decl("fontSize", px_len(16.0)),
                decl("lineHeight", px_len(40.0)),
                decl("textTransform", keyword("uppercase")),
            ],
            vec![text("label-text", "go now")],
        ));
        let line = node.text_lines.first().expect("laid-out line");
        assert_eq!(line.text, "GO NOW");
        assert!((line.height - 40.0).abs() < 0.01, "{line:?}");
        let (painted_text, y, height, baseline) = paint
            .flat_ops()
            .into_iter()
            .find_map(|op| {
                if let PaintOp::Text {
                    text,
                    y,
                    height,
                    baseline,
                    ..
                } = op
                {
                    Some((text.clone(), *y, *height, *baseline))
                } else {
                    None
                }
            })
            .expect("text op");
        assert_eq!(painted_text, "GO NOW");
        assert_eq!(y, (node.y + line.y) as f32);
        assert_eq!(height, line.height as f32);
        assert_eq!(baseline, (node.y + line.baseline) as f32);

        let (paint, _) = paint_single(element(
            "title",
            "div",
            vec![decl("textTransform", keyword("capitalize"))],
            vec![text("title-text", "hello wide world")],
        ));
        assert_eq!(texts(&paint), vec!["Hello Wide World"]);
    }

    #[test]
    fn outer_box_shadows_paint_and_inset_shadows_are_reported() {
        assert_eq!(
            parse_box_shadow("0px 1px 2px 0px #0000001a, 0 4px 6px -1px #00000033"),
            (
                vec![
                    Shadow {
                        offset_x: 0.0,
                        offset_y: 4.0,
                        blur: 6.0,
                        spread: -1.0,
                        rgba: 0x00000033
                    },
                    Shadow {
                        offset_x: 0.0,
                        offset_y: 1.0,
                        blur: 2.0,
                        spread: 0.0,
                        rgba: 0x0000001a
                    },
                ],
                vec![]
            )
        );
        let (shadows, gaps) =
            parse_box_shadow("inset 0px 2px 4px #00000022, 0px 1px 1px #000000ff");
        assert_eq!(shadows.len(), 1);
        assert_eq!(gaps, vec!["inset box-shadow not painted (unsupported)"]);
        assert_eq!(parse_box_shadow("none"), (vec![], vec![]));

        let (paint, node) = paint_single(element(
            "card",
            "div",
            vec![
                decl("height", px_len(60.0)),
                decl("background", color("#ffffff")),
                decl("borderRadius", px_len(12.0)),
                decl(
                    "boxShadow",
                    keyword("inset 0px 1px 0px #ffffff, 0px 10px 15px -3px #0000001a"),
                ),
            ],
            vec![],
        ));
        let ops = paint.flat_ops();
        let shadow_idx = ops
            .iter()
            .position(|op| matches!(op, PaintOp::Shadow { .. }))
            .expect("outer shadow");
        let PaintOp::Shadow {
            rect,
            radii,
            shadows,
        } = ops[shadow_idx]
        else {
            unreachable!()
        };
        assert_eq!(*rect, rect_of(&node));
        assert_eq!(*radii, [12.0; 4]);
        assert_eq!(shadows.len(), 1);
        assert!(!shadows.iter().any(|s| s.rgba == 0xffffffff));
        // Shadows paint beneath the box's own fill.
        let fill_idx = ops
            .iter()
            .position(|op| {
                matches!(
                    op,
                    PaintOp::Fill {
                        rgba: 0xffffffff,
                        ..
                    }
                )
            })
            .expect("test fixture");
        assert!(shadow_idx < fill_idx);
        assert!(
            paint
                .unverified
                .iter()
                .any(|gap| gap.contains("inset box-shadow")),
            "{:?}",
            paint.unverified
        );
    }

    #[test]
    fn outline_grows_by_width_plus_offset_and_paints_last() {
        let (paint, node) = paint_single(element(
            "focus",
            "button",
            vec![
                decl("width", px_len(80.0)),
                decl("height", px_len(32.0)),
                decl("borderRadius", px_len(6.0)),
                decl("outlineStyle", keyword("dashed")),
                decl("outlineWidth", px_len(2.0)),
                decl("outlineOffset", px_len(3.0)),
                decl("outlineColor", color("#2563eb")),
            ],
            vec![text("focus-label", "Go")],
        ));
        let ops = paint.flat_ops();
        let (idx, rect, radii, stroke) = ops
            .iter()
            .enumerate()
            .find_map(|(i, op)| {
                if let PaintOp::Outline {
                    rect,
                    radii,
                    stroke,
                } = op
                {
                    Some((i, *rect, *radii, *stroke))
                } else {
                    None
                }
            })
            .expect("outline");
        let base = rect_of(&node);
        assert_eq!(rect, base.dilate(5.0));
        assert_eq!(radii, [11.0; 4]);
        assert_eq!(
            stroke,
            Stroke {
                width: 2.0,
                rgba: 0x2563ebff,
                style: StrokeStyle::Dashed
            }
        );
        let text_idx = ops
            .iter()
            .position(|op| matches!(op, PaintOp::Text { text, .. } if text == "Go"))
            .expect("test fixture");
        assert!(text_idx < idx);
    }

    #[test]
    fn overflow_hidden_clips_descendants_to_the_rounded_padding_box() {
        let (paint, node) = paint_single(element(
            "clip",
            "div",
            vec![
                decl("width", px_len(100.0)),
                decl("height", px_len(40.0)),
                decl("borderWidth", px_len(2.0)),
                decl("borderStyle", keyword("solid")),
                decl("borderColor", color("#000000")),
                decl("borderRadius", px_len(10.0)),
                decl("overflowX", keyword("hidden")),
                decl("overflowY", keyword("hidden")),
            ],
            vec![element(
                "tall",
                "div",
                vec![
                    decl("height", px_len(200.0)),
                    decl("background", color("#ff00ff")),
                ],
                vec![],
            )],
        ));
        let (rect, radii, inner) = paint
            .ops
            .iter()
            .find_map(|op| {
                if let PaintOp::Clip { rect, radii, ops } = op {
                    Some((*rect, *radii, ops))
                } else {
                    None
                }
            })
            .expect("clip group");
        let base = rect_of(&node);
        assert_eq!(rect, base.inset(2.0, 2.0, 2.0, 2.0));
        assert_eq!(radii, [8.0; 4]);
        assert!(inner.iter().any(|op| matches!(
            op,
            PaintOp::Fill {
                rgba: 0xff00ffff,
                ..
            }
        )));
        // The overflowing child is not painted outside the clip group.
        assert!(!paint.ops.iter().any(|op| matches!(
            op,
            PaintOp::Fill {
                rgba: 0xff00ffff,
                ..
            }
        )));
    }

    #[test]
    fn single_axis_overflow_clip_is_unbounded_on_the_other_axis() {
        let (paint, node) = paint_single(element(
            "row",
            "div",
            vec![
                decl("width", px_len(100.0)),
                decl("height", px_len(20.0)),
                decl("borderRadius", px_len(10.0)),
                decl("overflowX", keyword("auto")),
            ],
            vec![text("row-text", "Scrolling row")],
        ));
        let PaintOp::Clip { rect, radii, .. } = paint
            .ops
            .iter()
            .find(|op| matches!(op, PaintOp::Clip { .. }))
            .expect("clip")
        else {
            unreachable!()
        };
        let base = rect_of(&node);
        assert_eq!((rect.x, rect.width), (base.x, base.width));
        assert!(rect.height > 1.0e6);
        assert_eq!(*radii, [0.0; 4]);
    }

    #[test]
    fn inherited_shadows_use_descendant_ink_apply_opacity_once_and_clear() {
        let shadow = json!({"kind":"textShadows","layers":[
            {"x":{"unit":"dp","value":-1},"y":{"unit":"px","value":2},"blur":{"unit":"px","value":4}},
            {"x":{"unit":"px","value":0},"y":{"unit":"px","value":0},"blur":{"unit":"px","value":0},"color":"#aabbcc80"}
        ]});
        let (paint, _) = paint_single(element(
            "outer",
            "div",
            vec![
                decl("textShadow", shadow),
                decl("opacity", json!({"kind":"number","value":0.5})),
            ],
            vec![
                element(
                    "inner",
                    "div",
                    vec![decl("color", color("#112233"))],
                    vec![text("line", "Ink")],
                ),
                element(
                    "none",
                    "div",
                    vec![decl(
                        "textShadow",
                        json!({"kind":"textShadows","layers":[]}),
                    )],
                    vec![text("plain", "Plain")],
                ),
            ],
        ));
        let ops = paint.flat_ops();
        let shadows = |label: &str| {
            ops.iter()
                .find_map(|op| match op {
                    PaintOp::Text {
                        text, text_shadows, ..
                    } if text == label => Some(text_shadows),
                    _ => None,
                })
                .expect("text operation")
        };
        let layers = shadows("Ink");
        assert_eq!(layers.len(), 2);
        assert_eq!((layers[0].x, layers[0].y, layers[0].blur), (-1., 2., 4.));
        assert_eq!(layers[0].color, Some(0x11223380));
        assert_eq!(layers[1].color, Some(0xaabbcc40));
        assert!(shadows("Plain").is_empty());
    }

    #[test]
    fn text_decorations_propagate_to_descendant_text() {
        let (paint, _) = paint_single(element(
            "link",
            "a",
            vec![
                decl("color", color("#2563eb")),
                decl("textDecorationLine", keyword("underline line-through")),
                decl("textDecorationColor", color("#ff0000")),
            ],
            vec![text("link-text", "Docs")],
        ));
        let (decoration, decoration_rgba, rgba) = paint
            .flat_ops()
            .into_iter()
            .find_map(|op| {
                if let PaintOp::Text {
                    text,
                    decoration,
                    decoration_rgba,
                    rgba,
                    ..
                } = op
                    && text == "Docs"
                {
                    Some((*decoration, *decoration_rgba, *rgba))
                } else {
                    None
                }
            })
            .expect("decorated text");
        assert_eq!(
            decoration,
            Decoration {
                underline: true,
                line_through: true,
                overline: false
            }
        );
        assert_eq!(decoration_rgba, 0xff0000ff);
        assert_eq!(rgba, 0x2563ebff);
    }

    #[test]
    fn truncated_inline_text_paints_the_measured_ellipsis() {
        let (paint, node) = paint_single(element(
            "trunc",
            "div",
            vec![
                decl("width", px_len(60.0)),
                decl("whiteSpace", keyword("nowrap")),
                decl("overflowX", keyword("hidden")),
                decl("inlineTruncation", keyword("ellipsis")),
            ],
            vec![text("trunc-text", "A very long label that cannot fit")],
        ));
        let texts = texts(&paint);
        assert!(
            texts.iter().any(|t| t.contains('…')) || !node.inline_ellipses.is_empty(),
            "{texts:?}"
        );
        assert!(
            !texts.contains(&"A very long label that cannot fit".to_owned()),
            "{texts:?}"
        );
        // Text stays inside the clipped padding box.
        assert!(
            paint
                .ops
                .iter()
                .any(|op| matches!(op, PaintOp::Clip { .. }))
        );
    }

    #[test]
    fn inline_svg_is_serialized_from_literals_and_rasterized_into_its_box() {
        let svg = json!({
            "kind": "element",
            "id": "icon",
            "tag": "svg",
            "props": {
                "viewBox": {"kind": "literal", "value": "0 0 24 24"},
                "width": {"kind": "literal", "value": 24},
                "fill": {"kind": "literal", "value": "none"},
                "stroke": {"kind": "literal", "value": "currentColor"},
                "strokeWidth": {"kind": "literal", "value": 2},
                "className": {"kind": "literal", "value": "lucide"}
            },
            "style": [
                decl("width", px_len(24.0)),
                decl("height", px_len(24.0)),
                decl("color", color("#16a34a")),
            ],
            "children": [{
                "kind": "element",
                "id": "icon-path",
                "tag": "path",
                "props": {"d": {"kind": "literal", "value": "M5 12h14"}},
                "location": loc()
            }],
            "location": loc()
        });
        let (paint, node) = paint_single(svg);
        let (rect, kind, raster) = paint
            .flat_ops()
            .into_iter()
            .find_map(|op| {
                if let PaintOp::Image {
                    rect, kind, raster, ..
                } = op
                {
                    Some((*rect, kind.clone(), raster.clone()))
                } else {
                    None
                }
            })
            .expect("svg surface");
        assert_eq!(rect, rect_of(&node));
        let ImageKind::Svg { markup } = kind else {
            panic!("svg kind")
        };
        assert!(markup.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(markup.contains("stroke=\"#16a34a\""), "{markup}");
        assert!(markup.contains("stroke-width=\"2\""), "{markup}");
        assert!(markup.contains("<path d=\"M5 12h14\"/>"), "{markup}");
        assert!(!markup.contains("lucide") && !markup.contains("width=\"24\""));
        assert_eq!((raster.width, raster.height), (48, 48));
        // The stroke is actually drawn in the rasterized surface.
        let bytes = raster.image.as_bytes(0).expect("test fixture");
        assert!(bytes.as_chunks::<4>().0.iter().any(|px| px[3] > 0));
    }

    #[test]
    fn typed_vector_styles_replace_svg_attributes() {
        let svg = json!({
            "kind": "element",
            "id": "icon",
            "tag": "svg",
            "props": {"viewBox": {"kind": "literal", "value": "0 0 24 24"}},
            "style": [decl("width", px_len(24.0)), decl("height", px_len(24.0))],
            "children": [{
                "kind": "element",
                "id": "icon-circle",
                "tag": "circle",
                "props": {
                    "r": {"kind": "literal", "value": 2},
                    "strokeLinecap": {"kind": "literal", "value": "butt"}
                },
                "style": [
                    decl("shapeRadius", px_len(8.0)),
                    decl("strokeLineCap", json!({"kind": "keyword", "value": "round"})),
                    decl("fillRule", json!({"kind": "keyword", "value": "evenodd"})),
                    decl("edgeRendering", json!({"kind": "keyword", "value": "crisp"}))
                ],
                "location": loc()
            }],
            "location": loc()
        });
        let (paint, _) = paint_single(svg);
        let markup = paint
            .flat_ops()
            .into_iter()
            .find_map(|op| match op {
                PaintOp::Image {
                    kind: ImageKind::Svg { markup },
                    ..
                } => Some(markup.clone()),
                _ => None,
            })
            .expect("svg surface");
        for attribute in [
            "r=\"8\"",
            "stroke-linecap=\"round\"",
            "fill-rule=\"evenodd\"",
            "shape-rendering=\"crispEdges\"",
        ] {
            assert!(markup.contains(attribute), "{markup}");
        }
        assert!(!markup.contains("butt"), "{markup}");
    }

    /// Chrome draws an instance with the transform of the `use`, then its x and y, then
    /// the target's own transform, and sizes a symbol instance by the symbol when the
    /// `use` has no size (measured: a symbol with `transform:scale(2)` used at x=10 y=5
    /// fills 10,5 to 30,25; a nested svg with `transform:translate(50px,20px)` at x=5 y=5
    /// is drawn at 55,25, and a use of it at x=100 at 155,25).
    #[test]
    fn nested_svg_and_symbol_transforms_are_drawn_once_and_in_instances() {
        let el = |id: &str, tag: &str, props: Value, style: Value, children: Vec<Value>| {
            let props = props
                .as_object()
                .into_iter()
                .flatten()
                .map(|(name, value)| (name.clone(), json!({"kind": "literal", "value": value})))
                .collect::<serde_json::Map<_, _>>();
            json!({"kind": "element", "id": id, "tag": tag, "props": props, "style": style,
                   "children": children, "location": loc()})
        };
        let transform = |operation: Value| {
            decl(
                "transform",
                json!({"kind": "transforms", "operations": [operation]}),
            )
        };
        let rect = |id: &str| {
            el(
                id,
                "rect",
                json!({"width": 10, "height": 10}),
                json!([]),
                vec![],
            )
        };
        let root: sm::Node = serde_json::from_value(el(
            "root",
            "svg",
            json!({"viewBox": "0 0 200 100"}),
            json!([]),
            vec![
                el(
                    "u3",
                    "use",
                    json!({"href": "#n", "x": 100}),
                    json!([]),
                    vec![],
                ),
                el(
                    "n",
                    "svg",
                    json!({"id": "n", "x": 5, "y": 5, "width": 10, "height": 10}),
                    json!([transform(
                        json!({"translate": {"x": {"value": 50, "unit": "px"},
                                                          "y": {"value": 20, "unit": "px"}}})
                    )]),
                    vec![rect("r3")],
                ),
                el(
                    "s",
                    "symbol",
                    json!({"id": "s", "viewBox": "0 0 10 10", "width": 10, "height": 10}),
                    json!([transform(json!({"scale": {"x": 2, "y": 2}}))]),
                    vec![rect("r1")],
                ),
                el(
                    "u1",
                    "use",
                    json!({"href": "#s", "x": 10, "y": 50}),
                    json!([]),
                    vec![],
                ),
            ],
        ))
        .expect("element");
        let sm::Node::Element(root) = root else {
            panic!("an element");
        };
        let (markup, issues) = serialize_svg(&root, 0x000000ff, 1440.0).expect("markup");
        assert!(issues.is_empty(), "{issues:?}");
        let sized = markup.replacen("<svg ", "<svg width=\"200\" height=\"100\" ", 1);
        let tree =
            resvg::usvg::Tree::from_str(&sized, &resvg::usvg::Options::default()).expect("tree");
        let mut pixmap = resvg::tiny_skia::Pixmap::new(200, 100).expect("pixmap");
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::identity(),
            &mut pixmap.as_mut(),
        );
        let alpha = |x, y| pixmap.pixel(x, y).map_or(0, |pixel| pixel.alpha());
        for (x, y, expected) in [
            (60, 30, 255),
            (160, 30, 255),
            (110, 30, 0),
            (11, 51, 255),
            (29, 69, 255),
            (31, 60, 0),
        ] {
            assert_eq!(alpha(x, y), expected, "{x},{y} {markup}");
        }
    }

    #[test]
    fn unresolved_svg_attributes_are_reported_not_guessed() {
        let svg = json!({
            "kind": "element",
            "id": "icon",
            "tag": "svg",
            "props": {"fill": {"kind": "context", "context": "ThemeContext"}},
            "style": [decl("width", px_len(24.0)), decl("height", px_len(24.0))],
            "location": loc()
        });
        let (paint, _) = paint_single(svg);
        assert!(
            !paint
                .flat_ops()
                .iter()
                .any(|op| matches!(op, PaintOp::Image { .. }))
        );
        assert!(
            paint
                .unverified
                .iter()
                .any(|gap| gap.starts_with("inline SVG not painted")),
            "{:?}",
            paint.unverified
        );
    }

    fn png_data_url(width: u32, height: u32) -> String {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([255, 0, 0, 255]));
        let mut bytes = Vec::new();
        image
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Png,
            )
            .expect("test fixture");
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    }

    #[test]
    fn data_url_images_paint_with_object_fit_and_other_sources_are_reported() {
        let img = json!({
            "kind": "element",
            "id": "hero",
            "tag": "img",
            "props": {"src": {"kind": "literal", "value": png_data_url(40, 20)}},
            "style": [
                decl("width", px_len(100.0)),
                decl("height", px_len(100.0)),
                decl("replacedContentFit", keyword("contain")),
                decl("borderRadius", px_len(8.0)),
            ],
            "location": loc()
        });
        let (paint, node) = paint_single(img);
        let (rect, draw, radii, raster) = paint
            .flat_ops()
            .into_iter()
            .find_map(|op| {
                if let PaintOp::Image {
                    rect,
                    draw,
                    radii,
                    raster,
                    kind: ImageKind::Bitmap,
                    ..
                } = op
                {
                    Some((*rect, *draw, *radii, raster.clone()))
                } else {
                    None
                }
            })
            .expect("bitmap surface");
        let base = rect_of(&node);
        assert_eq!(rect, base);
        assert_eq!((raster.width, raster.height), (40, 20));
        // contain: 100x50, centred vertically.
        assert_eq!(
            draw,
            Rect {
                x: base.x,
                y: base.y + 25.0,
                width: 100.0,
                height: 50.0
            }
        );
        assert_eq!(radii, [8.0; 4]);
        // BGRA order: red lands in the third byte.
        assert_eq!(
            &raster.image.as_bytes(0).expect("test fixture")[..4],
            &[0, 0, 255, 255]
        );

        let remote = json!({
            "kind": "element",
            "id": "remote",
            "tag": "img",
            "props": {"src": {"kind": "literal", "value": "/avatars/01.png"}},
            "style": [decl("width", px_len(32.0)), decl("height", px_len(32.0))],
            "location": loc()
        });
        let (paint, _) = paint_single(remote);
        assert!(
            paint
                .unverified
                .iter()
                .any(|gap| gap == "image not painted: source bytes are not archived with the run"),
            "{:?}",
            paint.unverified
        );
    }

    #[test]
    fn object_fit_geometry() {
        let area = Rect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
        };
        let center = (0.5, 0.5);
        assert_eq!(fitted_rect(area, (20.0, 20.0), Fit::Fill, center), area);
        assert_eq!(
            fitted_rect(area, (20.0, 20.0), Fit::Contain, center),
            Rect {
                x: 25.0,
                y: 0.0,
                width: 50.0,
                height: 50.0
            }
        );
        assert_eq!(
            fitted_rect(area, (20.0, 20.0), Fit::Cover, (0.0, 0.0)),
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0
            }
        );
        assert_eq!(
            fitted_rect(area, (20.0, 20.0), Fit::ScaleDown, center),
            Rect {
                x: 40.0,
                y: 15.0,
                width: 20.0,
                height: 20.0
            }
        );
    }

    #[test]
    fn children_paint_in_z_index_order() {
        let (paint, _) = paint_single(element(
            "stack",
            "div",
            vec![decl("height", px_len(40.0))],
            vec![
                element(
                    "front",
                    "div",
                    vec![
                        decl("height", px_len(10.0)),
                        decl("zIndex", json!({"kind": "number", "value": 2})),
                        decl("background", color("#00ff00")),
                    ],
                    vec![],
                ),
                element(
                    "back",
                    "div",
                    vec![
                        decl("height", px_len(10.0)),
                        decl("background", color("#0000ff")),
                    ],
                    vec![],
                ),
            ],
        ));
        let ops = paint.flat_ops();
        let front = ops
            .iter()
            .position(|op| {
                matches!(
                    op,
                    PaintOp::Fill {
                        rgba: 0x00ff00ff,
                        ..
                    }
                )
            })
            .expect("test fixture");
        let back = ops
            .iter()
            .position(|op| {
                matches!(
                    op,
                    PaintOp::Fill {
                        rgba: 0x0000ffff,
                        ..
                    }
                )
            })
            .expect("test fixture");
        assert!(back < front);
    }

    #[test]
    fn saved_run_cards_come_from_the_model_not_the_capture() {
        use rusqlite::{Connection, params};
        const SCHEMA: &str = include_str!("../../../packages/db/migrations/0001_initial.sql");
        let home = tempfile::tempdir().expect("test fixture");
        let conn = Connection::open(home.path().join("dui.db")).expect("test fixture");
        conn.execute_batch(SCHEMA).expect("test fixture");
        let project_id = dui_core::model::Project::new("/repo/demo", "demo-app")
            .expect("test fixture")
            .id()
            .as_str()
            .to_owned();
        conn.execute(
            "INSERT INTO projects (id, display_name, primary_root) VALUES (?1, 'demo-app', '/repo/demo')",
            params![&project_id],
        )
        .expect("test fixture");
        conn.execute(
            "INSERT INTO worktrees (id, project_id, path, app_relative, branch) VALUES ('wt-1', ?1, '/repo/demo', '.', 'main')",
            params![&project_id],
        )
        .expect("test fixture");
        conn.execute(
            "INSERT INTO commits (id, project_id, git_sha, dirty, tree_digest) VALUES ('cm-1', ?1, 'abc', 0, NULL)",
            params![&project_id],
        )
        .expect("test fixture");
        conn.execute(
            "INSERT INTO runs (id, project_id, worktree_id, commit_id, kind_json, created_at_ms, environment_json, source_files_json)
             VALUES ('run-1', ?1, 'wt-1', 'cm-1', '{\"kind\":\"map\"}', 1000, '{}', '[]')",
            params![&project_id],
        )
        .expect("test fixture");
        for (id, path) in [("screen-a", "/"), ("screen-b", "/settings")] {
            conn.execute(
                "INSERT INTO screens (id, path, origin_json) VALUES (?1, ?2, '{\"kind\":\"entry\"}')",
                params![id, path],
            )
            .expect("test fixture");
            conn.execute(
                "INSERT INTO run_screens (run_id, screen_id) VALUES ('run-1', ?1)",
                params![id],
            )
            .expect("test fixture");
        }
        drop(conn);
        let run_dir = home
            .path()
            .join("projects")
            .join(&project_id)
            .join("runs")
            .join("run-1");
        fs::create_dir_all(&run_dir).expect("test fixture");
        write_run(&run_dir, &instance_source_model());
        fs::write(
            run_dir.join("report.json"),
            json!({"sourceModel": DEFAULT_MODEL_FILE, "expandedModel": DEFAULT_EXPANDED_MODEL_FILE})
                .to_string(),
        )
        .expect("test fixture");
        fs::write(
            run_dir.join(DEFAULT_EXPANDED_MODEL_FILE),
            expanded_model().to_string(),
        )
        .expect("test fixture");
        // An optional capture sits next to the run; it must not become the card.
        fs::write(run_dir.join("screen.png"), b"\x89PNG\r\n\x1a\n").expect("test fixture");

        let ws = crate::store::load_workspace(home.path()).expect("test fixture");
        let run = &ws.runs[0];
        assert_eq!(run.run_dir.as_deref(), Some(run_dir.as_path()));
        let model = load_run_model(run.run_dir.as_deref());
        let home_screen = run
            .screens
            .iter()
            .find(|s| s.path == "/")
            .expect("test fixture");
        let settings = run
            .screens
            .iter()
            .find(|s| s.path == "/settings")
            .expect("test fixture");
        let paint = painted(card_for_screen(
            &model,
            &home_screen.id,
            &home_screen.path,
            1280,
            800,
        ));
        assert_eq!(paint.origin, ModelOrigin::Expanded);
        assert!(texts(&paint).contains(&"Expanded card".to_owned()));
        assert!(
            !paint
                .flat_ops()
                .iter()
                .any(|op| matches!(op, PaintOp::Image { .. }))
        );
        assert_eq!(
            card_for_screen(&model, &settings.id, &settings.path, 1280, 800),
            CardModel::Unrenderable("source model has no screen for /settings".to_owned())
        );
    }
}
