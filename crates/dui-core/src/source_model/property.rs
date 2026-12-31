//! The style properties of the model.

use super::value::StyleValue;
use serde::{Deserialize, Serialize};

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
    /// ink. The keyword selects a sizing rule. The renderer computes its used width.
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
    OverflowClipRadius,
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
    /// Flutter `foregroundDecoration`), or `border` to draw the border over the content
    /// (GPUI Style). Otherwise `none` or a fill layer list, laid out like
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
    /// nearest scroll container starts. The first such box in tree order wins. `into-view`,
    /// which CSS does not have, scrolls no further than the box needs to be in sight.
    InitialScrollTarget,
    /// Where a scroll container starts without an initial target: the horizontal, then the
    /// vertical alignment of the scrolled content in the scrollport (SwiftUI
    /// `defaultScrollAnchor`, Android `stackFromBottom`). CSS starts at `start start`.
    InitialScrollPosition,
    /// How far the content of a scroll container is scrolled from its left edge when it is
    /// first shown (UIKit `contentOffset`, SwiftUI `ScrollPosition(x:)`). Not in CSS.
    InitialScrollOffsetX,
    /// The same from the top edge.
    InitialScrollOffsetY,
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
    /// CSS Fonts 4 font-variant-caps: the capitals the text asks for. The font's features
    /// draw them when it has them, smaller capitals are made up otherwise.
    FontVariantCaps,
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
    /// MathML Core math-depth: how many script levels deep a part of a formula is, by which
    /// `fontSize: math` scales the text.
    MathDepth,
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
    /// The light that casts the elevation shadow: Material's published levels, a light above
    /// the window (Android), or one from above and in front (Flutter `Canvas.drawShadow`).
    ElevationLight,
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
    /// A line height that is a multiple of the font's own normal line height
    /// (`NSParagraphStyle.lineHeightMultiple`).
    LineHeightMultiple,
    /// The font family of the strut every line box of a block starts with (Flutter
    /// `StrutStyle.fontFamily`); `auto` is the block's own font, as in CSS.
    LineStrutFontFamily,
    /// The font size of the line strut (`StrutStyle.fontSize`).
    LineStrutFontSize,
    /// The font weight of the line strut (`StrutStyle.fontWeight`).
    LineStrutFontWeight,
    /// The font style of the line strut (`StrutStyle.fontStyle`).
    LineStrutFontStyle,
    /// The line height of the line strut as a multiple of its font size, or the font's
    /// normal one (`StrutStyle.height`).
    LineStrutLineHeight,
    /// Extra room added evenly above and below the line strut: the font's own leading, or a
    /// multiple of the strut's font size (`StrutStyle.leading`).
    LineStrutLeading,
    /// The share of the strut's extra line height placed above its glyphs
    /// (`StrutStyle.leadingDistribution`).
    LineStrutLeadingDistribution,
    /// Whether the strut is the least height of each line or its exact height
    /// (`StrutStyle.forceStrutHeight`).
    LineStrutMode,
    /// Whether the first and last line keep room for the tallest glyphs of the font (Android
    /// `includeFontPadding`).
    FontExtentPadding,
    /// Where truncated text shows its ellipsis (Android `ellipsize`, SwiftUI `truncationMode`).
    /// The flush positions keep the suffix at the line end by letting the ellipsis
    /// advance through the remaining space without stretching its ink.
    /// A balanced middle reserves equal advances for the two retained runs.
    TruncationPosition,
    /// Where a line begins that is wider than its box: at the start edge, at the left edge, or
    /// where its alignment puts it (`UILabel`, `NSTextField` and the text systems of Apple).
    OverlongLineAlign,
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
    /// Whether content is one that `contentRedaction: privacy` replaces (SwiftUI
    /// `privacySensitive(_:)`).
    ContentPrivacy,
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
    /// Where a bent wheel is seen from: how far before its center across the scroll axis, as
    /// a part of its size there (Flutter `offAxisFraction`).
    WheelOffAxis,
    /// How closely the rows of a bent wheel follow each other (Flutter `squeeze`).
    WheelCompactness,
    /// The inverse of the distance in pixels a bent wheel is seen from (Flutter `perspective`).
    WheelPerspective,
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
    /// spaces, tabs, other separators, line breaks, controls and Unicode default
    /// ignorables. Inherited.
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
    /// The smallest square a control takes part in layout with, so that it can be touched:
    /// the frame grows to at least this size and the drawn control stays centered in it at
    /// its own size (Flutter `MaterialTapTargetSize.padded`, Compose
    /// `minimumInteractiveComponentSize`). `0` adds nothing.
    MinInteractiveSize,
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
    /// which starts at that of `repeatedCopyColor` (Core Animation
    /// `CAReplicatorLayer.instanceRedOffset`).
    RepeatedCopyRedStep,
    /// What each next copy of `repeatedCopies` adds to the factor its green is multiplied by,
    /// which starts at that of `repeatedCopyColor` (Core Animation
    /// `CAReplicatorLayer.instanceGreenOffset`).
    RepeatedCopyGreenStep,
    /// What each next copy of `repeatedCopies` adds to the factor its blue is multiplied by,
    /// which starts at that of `repeatedCopyColor` (Core Animation
    /// `CAReplicatorLayer.instanceBlueOffset`).
    RepeatedCopyBlueStep,
    /// What each next copy of `repeatedCopies` adds to its opacity, which starts at that of
    /// `repeatedCopyColor` (Core Animation `CAReplicatorLayer.instanceAlphaOffset`).
    RepeatedCopyOpacityStep,
    /// The colour every copy of `repeatedCopies`, the first included, is multiplied by before
    /// the steps move it: its red, green, blue and opacity are the factors of the first copy
    /// (Core Animation `CAReplicatorLayer.instanceColor`, opaque white by default).
    RepeatedCopyColor,
    /// How many milliseconds later each next copy of `repeatedCopies` plays the motions of the
    /// content than the copy before it; negative plays them earlier (Core Animation
    /// `CAReplicatorLayer.instanceDelay`).
    RepeatedCopyDelay,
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
    /// How a surface reflects the lights of `surfaceLighting`, as quoted parts: `diffuse
    /// <color>`, `specular <color> <shininess>`, `fresnel <reflectivity> <intensity>` (Compose
    /// `SurfaceMaterial`).
    SurfaceReflection,
    /// The relief of a lit surface, quoted: `flat`, `convex` or `concave`, its thickness and
    /// the width of its bevel in pixels (Compose `SurfaceGeometrySpec`).
    SurfaceRelief,
    /// How the reflected light is mixed with the content under it (Compose
    /// `Modifier.illuminate`).
    SurfaceLightingBlend,
    /// The width of the base of a popover's arrow (UIKit `UIPopoverBackgroundView.arrowBase()`,
    /// Compose tooltip `caretSize`).
    PopoverArrowWidth,
    /// How far the arrow of a popover stands out from its edge (UIKit `arrowHeight()`, Compose
    /// tooltip `caretSize`).
    PopoverArrowHeight,
    /// How far the arrow of a popover lies from the middle of its edge, toward the right or the
    /// bottom (UIKit `UIPopoverBackgroundView.arrowOffset`).
    PopoverArrowOffset,
    /// The room a popup keeps to the top edge of its containing block (UIKit
    /// `popoverLayoutMargins`).
    PlacementMarginTop,
    /// The room a popup keeps to the bottom edge of its containing block (UIKit
    /// `popoverLayoutMargins`).
    PlacementMarginBottom,
    /// The room a popup keeps to the left edge of its containing block (UIKit
    /// `popoverLayoutMargins`).
    PlacementMarginLeft,
    /// The room a popup keeps to the right edge of its containing block (UIKit
    /// `popoverLayoutMargins`).
    PlacementMarginRight,
    /// Where the marks of a slider stand, as quoted shares of its track from 0 to 1 (SwiftUI
    /// `SliderTick`, UIKit `UISlider.TrackConfiguration.Tick.position`). `auto` spreads
    /// `tickMarks` evenly.
    TickMarkPositions,
    /// How many of the marks are drawn larger, spread evenly
    /// (`NSLevelIndicator.numberOfMajorTickMarks`).
    MajorTickMarks,
    /// The distance at which neighbouring glass surfaces in a container start to join (SwiftUI
    /// `GlassEffectContainer(spacing:)`, UIKit `UIGlassContainerEffect.spacing`).
    MaterialUnionDistance,
    /// How many times brighter than standard white the content was made to go (Core Animation
    /// `contentsHeadroom`). `dynamicRangeLimit` says how much of it is shown.
    DynamicRangeHeadroom,
    /// Whether content brighter than the display is mapped into its range (Core Animation
    /// `CALayer.toneMapMode`).
    ToneMapping,
    /// The text of a list marker, quoted, with `{decimal}`, `{lower-alpha}` and the other
    /// counter styles in place of the number and `{enclosing}` in place of the marker of the
    /// outer item (`NSTextList.markerFormat`, `.prependEnclosingMarker`).
    ListMarkerFormat,
    /// How much of the line gap of its font a line keeps: `none` leaves it out, `below` keeps
    /// the whole gap under the line (`usesFontLeading`), a length is the gap of a text style
    /// between two lines (`UIFont.leading`), and the others are the variants of a system font
    /// (SwiftUI `Font.leading(_:)`, `UIFontDescriptor.SymbolicTraits.traitTightLeading`).
    FontLeading,
    /// The size of a symbol relative to the text beside it (SwiftUI `imageScale(_:)`,
    /// `UIImage.SymbolScale`).
    SymbolScale,
    /// Whether each layer of a symbol is filled with a flat color or with a gradient made from
    /// it (SwiftUI `symbolColorRenderingMode(_:)`).
    SymbolColorRenderingMode,
    /// How a variable symbol shows its value: by coloring its layers or by drawing part of its
    /// outline (SwiftUI `symbolVariableValueMode(_:)`).
    SymbolVariableValueMode,
    /// Whether a system material looks as in an active or an inactive window (SwiftUI
    /// `materialActiveAppearance(_:)`).
    MaterialActivity,
    /// Whether a system material is the emphasized one of its kind
    /// (`NSVisualEffectView.isEmphasized`).
    MaterialEmphasis,
    /// The system whose materials `surfaceMaterial` means: an iPhone's look other than a Mac's.
    SurfaceMaterialSystem,
    /// How an image drawn smaller than its pixels is resampled (Core Animation
    /// `minificationFilter`).
    ImageMinification,
    /// The bias of the level of detail that `mipmap` picks (Core Animation
    /// `minificationFilterBias`).
    ImageMinificationBias,
    /// The edges of a box that are smoothed when they do not fall on device pixels (Core
    /// Animation `edgeAntialiasingMask`).
    EdgeAntialiasing,
    /// How far glyph outlines are fitted to device pixels (GTK `gtk-xft-hintstyle`).
    GlyphHinting,
    /// Whether glyphs may stand between device pixels (Compose `TextMotion`, Core Animation
    /// `allowsFontSubpixelQuantization`).
    GlyphPlacement,
    /// How far right of the lens the center of the content it shows lies (Flutter
    /// `RawMagnifier.focalPointOffset`).
    LensFocusOffsetX,
    /// How far below the lens the center of the content it shows lies (Flutter
    /// `RawMagnifier.focalPointOffset`).
    LensFocusOffsetY,
    /// Clockwise quarter turns of a box that its parent sees: an odd number swaps the width and
    /// height it takes (Flutter `RotatedBox.quarterTurns`).
    LayoutQuarterTurns,
    /// How much longer than its line a text may be, as a part of the line, for its letters to
    /// move together instead of being cut (`NSParagraphStyle.tighteningFactorForTruncation`).
    TruncationTighteningLimit,
    /// Where children aligned by baseline stand in a row that is higher than they need (GTK
    /// `Box.baseline-position`).
    BaselineGroupPosition,
    /// The child, counted from 0, whose baseline is the baseline of the box (GTK
    /// `Box.baseline-child`, Android `baselineAlignedChildIndex`). With `none` the box has no
    /// baseline and is centred among boxes that are aligned by theirs.
    BaselineChild,
    /// The outline that casts the box shadow in place of the border box, as one path in pixels
    /// (Core Animation `shadowPath`).
    ShadowOutline,
    /// What a percentage of a corner radius is of: each axis of the box, as in CSS, or its
    /// shorter side (Compose `CornerSize(percent)`).
    CornerRadiusBasis,
    /// What the shares of the free room that growing children take are rounded down to. The rest
    /// stays free at the end (Compose `ShortNavigationBar`).
    FlexShareRounding,
    /// The step whose multiple the width of a content-sized box is rounded up to (Flutter
    /// `IntrinsicWidth.stepWidth`). `0` does not round.
    WidthStep,
    /// The step whose multiple the height of a content-sized box is rounded up to (Flutter
    /// `IntrinsicWidth.stepHeight`). `0` does not round.
    HeightStep,
    /// Whether the width of a text holds the advances of its glyphs or also their ink;
    /// `ink-shifted` also moves the text so that its start ink fits (Android
    /// `useBoundsForWidth`, `shiftDrawingOffsetForStartOverhang`).
    TextWidthMeasure,
    /// How far the background of a run of text reaches above it without moving the text
    /// (Compose `BackgroundAnnotation.spread`).
    TextBackgroundSpreadTop,
    /// How far the background of a run of text reaches below it (Compose
    /// `BackgroundAnnotation.spread`).
    TextBackgroundSpreadBottom,
    /// How far the background of a run of text reaches before its start (Compose
    /// `BackgroundAnnotation.spread`).
    TextBackgroundSpreadStart,
    /// How far the background of a run of text reaches past its end (Compose
    /// `BackgroundAnnotation.spread`).
    TextBackgroundSpreadEnd,
    /// Whether the backgrounds of the lines of one run are drawn apart or as one outline
    /// (Compose `BackgroundAnnotation.mergeLines`).
    TextBackgroundJoin,
    /// Whether the background of a run of text is as high as its font or as the whole line (GTK
    /// `TextTag.background-full-height`).
    TextBackgroundHeight,
    /// The step between the font sizes `textFit` tries (Android `autoSizeStepGranularity`).
    TextFitStep,
    /// The font sizes in pixels that `textFit` may choose, as a quoted list (Android
    /// `autoSizePresetSizes`).
    TextFitSizes,
    /// Whether the text cursor is painted over or under the text (Flutter
    /// `paintCursorAboveText`).
    CaretLayer,
    /// How far the text cursor is drawn right of its place (Flutter `cursorOffset`).
    CaretOffsetX,
    /// How far the text cursor is drawn below its place (Flutter `cursorOffset`).
    CaretOffsetY,
    /// The width of the text cursor as a part of its height (GTK `gtk-cursor-aspect-ratio`).
    CaretAspectRatio,
    /// Whether a glyph that the font lacks is taken from another font (GTK `TextTag.fallback`).
    FontFallback,
    /// Whether the glyphs of a fallback font may make a line higher (Android
    /// `fallbackLineSpacing`).
    FallbackFontSpacing,
    /// The background of every second row of a list or table; `auto` is the system's
    /// (`NSTableView.usesAlternatingRowBackgroundColors`).
    RowStripeColor,
    /// The scale of a run of text beside the main one; `secondary` is the smaller one that the
    /// font chooses (SwiftUI `textScale(_:)`).
    TextScale,
    /// The color that fills the corners cut off by the corner radii (React Native
    /// `overlayColor`).
    CornerFillColor,
    /// Whether the track of a slider or switch is left out around its thumb (Android
    /// `splitTrack`).
    TrackGap,
    /// The length of each dash of a dashed border (Android shape `dashWidth`).
    BorderDashLength,
    /// The gap between the dashes of a dashed border (Android shape `dashGap`).
    BorderDashGap,
    /// The room before each paragraph but the first
    /// (`NSParagraphStyle.paragraphSpacingBefore`).
    ParagraphSpacingBefore,
    /// The edges of a scrolled area at which a line shows that content goes on (Android
    /// `scrollIndicators`).
    ScrollEdgeLine,
    /// The thickness of a scroll bar (Android `scrollbarSize`, GPUI `scrollbar_width`).
    ScrollbarThickness,
    /// A blur whose radius changes across the box, quoted: `linear <x0> <y0> <x1> <y1>` or
    /// `radial <x> <y> <radius>` in shares of the box, then `<place> <radius in pixels>` for
    /// each stop (Compose `BlurRadiusSpec`).
    BlurRamp,
    /// The area that the text of a box flows around, as one path in pixels from its content box
    /// (`NSTextContainer.exclusionPaths`).
    TextExclusion,
    /// How the line height acts on lines with taller content: every line keeps it, grows from
    /// it, or is measured by its own content (Compose `LineHeightStyle.Mode`).
    LineHeightMode,
    /// How strongly a box placed by `edgeConstraint` keeps to the width of its content when
    /// there is room, as a priority of those rules; `auto` is 250 (UIKit and AppKit
    /// `setContentHuggingPriority`).
    ContentHuggingX,
    /// How strongly a box placed by `edgeConstraint` keeps to the height of its content when
    /// there is room, as a priority of those rules; `auto` is 250 (UIKit and AppKit
    /// `setContentHuggingPriority`).
    ContentHuggingY,
    /// How strongly a box placed by `edgeConstraint` refuses to be narrower than its content,
    /// as a priority of those rules; `auto` is 750 (UIKit and AppKit
    /// `setContentCompressionResistancePriority`).
    ContentResistanceX,
    /// How strongly a box placed by `edgeConstraint` refuses to be lower than its content, as a
    /// priority of those rules; `auto` is 750 (UIKit and AppKit
    /// `setContentCompressionResistancePriority`).
    ContentResistanceY,
    /// Whether the boxes inside with `topLayer: painted` are painted at the end of this box, in
    /// its clip and opacity and below what follows it, and not above the whole document
    /// (Compose `SharedTransitionLayout`, whose overlay holds its shared elements).
    TopLayerScope,
    /// What the shadow of a light source draws under its box, which shows when the box is
    /// see-through: nothing, its band and nothing beyond, or all of it (Android decides it by
    /// the opacity of the view's `Outline`).
    ElevationUnderBox,
    /// Whether the advance of each glyph is a whole number of device pixels, before kerning and
    /// letter spacing (Android font hinting, Compose `TextMotion.Static`).
    GlyphAdvanceRounding,
    /// What the ascent and the descent of a font are rounded to where its lines take their
    /// height from them: each to the nearest px, nothing, or up to a whole px (Pango, without and
    /// with hinted metrics).
    FontMetricsRounding,
    /// What the width that a text takes is rounded up to (AppKit `intrinsicContentSize` of a
    /// label: device pixels; of a button: whole points).
    TextWidthRounding,
    /// The rectangle that takes the place of the border box for what a box paints itself: its
    /// background, borders, outline and shadows. `none`, or a clip shape list of one `inset()`,
    /// `xywh()` or `rect()` with no reference box, resolved against the border box. The content
    /// keeps its layout (an Android view on its way to another size, whose children are laid out
    /// once).
    DecorationArea,
    /// Which items of a row or a column give way where they do not fit: all of them by their
    /// `shrink` factors (`together`), or the last ones first (`last-first`), as in Compose, which
    /// measures one child after the other in the room that is left.
    ShrinkOrder,
    /// Whether the letter spacing beside the first and the last letter of a line counts
    /// (Android: a line of n letters has n - 1 of them).
    LetterSpacingEdges,
    /// How far the block of a progress bar without a value is on its way along the bar, from 0
    /// at the start to 1 at the end. An animation moves it.
    ActivityOffset,
    /// The marks at both ends of selected text by which a finger moves them (Flutter
    /// `TextSelectionControls.buildHandle`).
    SelectionHandles,
    /// The color of those marks (Flutter `TextSelectionThemeData.selectionHandleColor`).
    SelectionHandleColor,
    /// The ascent of the first available font of a text in place of the font's own, as a part of
    /// the font size (`ascent-override` of a web font, for a font that comes with the system).
    FontAscentOverride,
    /// The descent of the first available font of a text in place of the font's own, as a part of
    /// the font size (`descent-override` of a web font).
    FontDescentOverride,
    /// Whether letters keep the spacing that their font brings for each size (the `trak` table of
    /// Apple's system font). Flutter draws every font without it.
    FontTracking,
}

/// Styles that dui no longer reads from a page, lays out or draws, because no page that was
/// found uses them. Version 1 of the schema only grows, so the names stay: a map written
/// earlier still opens, and a value other than the initial one is reported as not applied.
pub const RETIRED_STYLES: &[StyleProperty] = &[
    StyleProperty::BalancedLineCount,
    StyleProperty::EmbeddedContentSizing,
    StyleProperty::MarginTrim,
    StyleProperty::BaselineSource,
    StyleProperty::TextDecorationInsetStart,
    StyleProperty::TextDecorationInsetEnd,
    StyleProperty::TextEmphasisMark,
    StyleProperty::TextEmphasisPosition,
    StyleProperty::TextEmphasisColor,
    StyleProperty::CombinedUprightText,
    StyleProperty::VerticalGlyphOrientation,
    StyleProperty::FontPalette,
    StyleProperty::FontSizeAdjust,
    StyleProperty::FontSizeAdjustMetric,
    StyleProperty::FontSynthesisSmallCaps,
    StyleProperty::WrapShape,
    StyleProperty::WrapShapeMargin,
    StyleProperty::WrapShapeImageThreshold,
    StyleProperty::MathDepth,
    StyleProperty::MathStyle,
    StyleProperty::MathShift,
];

/// Words of other styles that are retired in the same way: they set formulas.
pub const RETIRED_KEYWORDS: &[(StyleProperty, &str)] = &[
    (StyleProperty::Display, "math"),
    (StyleProperty::Display, "block math"),
    (StyleProperty::FontSize, "math"),
    (StyleProperty::TextTransform, "math-auto"),
];

/// Whether the value is one of [`RETIRED_KEYWORDS`].
pub fn retired_keyword(property: StyleProperty, value: &StyleValue) -> bool {
    matches!(value, StyleValue::Keyword { value }
        if RETIRED_KEYWORDS.contains(&(property, value.as_str())))
}

impl StyleProperty {
    /// Whether the style is one of [`RETIRED_STYLES`].
    pub fn retired(self) -> bool {
        RETIRED_STYLES.contains(&self)
    }
}
