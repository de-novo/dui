import { replayCanvasFrame } from "./canvas-frame.js";
import { paintDrawing } from "./canvas-drawing.js";
import { drawingGradient } from "./drawing-gradient.js";
import { drawingMesh } from "./drawing-mesh.js";
import { drawingFont, drawingLine, drawingLines, drawingTextBox } from "./drawing-text.js";
import { beginDrawingLayer, drawingFiltered, endDrawingLayer } from "./drawing-layers.js";
import { drawingContinued, drawingFilterPrimitives, drawingFilter } from "./drawing-filter.js";
import {
  drawingPictureKey,
  eachDrawingPicture,
  drawingPictureRect,
  drawnScale,
  drawingPattern,
  drawingSmoothing,
} from "./drawing-picture.js";
import {
  projectPoint,
  invertProjection,
  projectionArea,
  projectLayer,
} from "./drawing-projection.js";
import {
  drawingPath,
  drawingFlood,
  drawingStyle,
  drawingPen,
  drawingShape,
  drawingHardShape,
  drawingBlended,
  drawingImage,
  drawingPainted,
} from "./drawing-paint.js";
import {
  drawsChildren,
  drawingSides,
  loadDrawingImage,
  elementPicture,
  drawingAssets,
  hostDrawing,
} from "./drawing-host.js";
import { boxPathCss } from "./box-path-css.js";
import { elevationCss } from "./elevation-css.js";
import { gradientCss } from "./gradient-css.js";
import { edgeCutout, edgeCutoutBox, edgeCutoutShape } from "./edge-cutout.js";
import { nativeBox } from "./native-box.js";
import { nativeText } from "./native-text.js";
import { lineStrut, strutLineHeight } from "./line-strut-css.js";
import { simpleCss } from "./simple-css.js";
import { installSymbolFonts, symbolNode } from "./symbols.js";
import { settleStyleAnimations } from "./style-animations.js";
import type { Json } from "./cells.js";
import { readElementScroll, restoreElementScroll } from "./element-scroll.js";
import { pseudoRule } from "./pseudo-rules.js";
import { drawStrokesApart } from "./apart-strokes.js";
import { stackLaneGrids } from "./lane-grids.js";
import { growTableColumns } from "./table-grow.js";
import { trimLetterSpacingEdges } from "./letter-spacing-edges.js";
import { roundTextWidths } from "./text-width-rounding.js";
import { serveItemsInOrder } from "./shrink-order.js";
import { raisePaintedTopLayers } from "./top-layer-paint.js";
import { magnifyLensRows } from "./lens-magnification.js";
import { clearInteractiveFrames, frameInteractiveAreas } from "./interactive-frame.js";
import { clearGlyphRounding, roundGlyphAdvances } from "./glyph-advance-rounding.js";
import {
  clearDecorationLayers,
  decorationBlocked,
  decorationRectangle,
  paintOnDecorationAreas,
} from "./decoration-area.js";

export const elementScrollScript = `const gradientCss = ${gradientCss.toString()};
const simpleCss = ${simpleCss.toString()};
const elevationCss = ${elevationCss.toString()};
const boxPathCss = ${boxPathCss.toString()};
const symbolNode = ${symbolNode.toString()};
const installSymbolFonts = ${installSymbolFonts.toString()};
const nativeText = ${nativeText.toString()};
const lineStrut = ${lineStrut.toString()};
const strutLineHeight = ${strutLineHeight.toString()};
const nativeBox = ${nativeBox.toString()};
const edgeCutout = ${edgeCutout.toString()};
const edgeCutoutBox = ${edgeCutoutBox.toString()};
const edgeCutoutShape = ${edgeCutoutShape.toString()};
const replayCanvasFrame = ${replayCanvasFrame.toString()};
const paintDrawing = ${paintDrawing.toString()};
const drawingGradient = ${drawingGradient.toString()};
const drawingMesh = ${drawingMesh.toString()};
const drawingFont = ${drawingFont.toString()};
const drawingLine = ${drawingLine.toString()};
const drawingLines = ${drawingLines.toString()};
const drawingTextBox = ${drawingTextBox.toString()};
const drawingFilterPrimitives = ${drawingFilterPrimitives.toString()};
const drawingContinued = ${drawingContinued.toString()};
const drawingFilter = ${drawingFilter.toString()};
const drawingPictureKey = ${drawingPictureKey.toString()};
const eachDrawingPicture = ${eachDrawingPicture.toString()};
const drawingPictureRect = ${drawingPictureRect.toString()};
const drawnScale = ${drawnScale.toString()};
const drawingImage = ${drawingImage.toString()};
const drawingFiltered = ${drawingFiltered.toString()};
const beginDrawingLayer = ${beginDrawingLayer.toString()};
const endDrawingLayer = ${endDrawingLayer.toString()};
const drawingPattern = ${drawingPattern.toString()};
const drawingSmoothing = ${drawingSmoothing.toString()};
const projectPoint = ${projectPoint.toString()};
const invertProjection = ${invertProjection.toString()};
const projectionArea = ${projectionArea.toString()};
const projectLayer = ${projectLayer.toString()};
const drawingPath = ${drawingPath.toString()};
const drawingFlood = ${drawingFlood.toString()};
const drawingStyle = ${drawingStyle.toString()};
const drawingPen = ${drawingPen.toString()};
const drawingShape = ${drawingShape.toString()};
const drawingHardShape = ${drawingHardShape.toString()};
const drawingBlended = ${drawingBlended.toString()};
const drawingPainted = ${drawingPainted.toString()};
const drawsChildren = ${drawsChildren.toString()};
const drawingSides = ${drawingSides.toString()};
const loadDrawingImage = ${loadDrawingImage.toString()};
const elementPicture = ${elementPicture.toString()};
const drawingAssets = ${drawingAssets.toString()};
const hostDrawing = ${hostDrawing.toString()};
const readElementScroll = ${readElementScroll.toString()};
const restoreElementScroll = ${restoreElementScroll.toString()};
const pseudoRule = ${pseudoRule.toString()};
const drawStrokesApart = ${drawStrokesApart.toString()};
const stackLaneGrids = ${stackLaneGrids.toString()};
const growTableColumns = ${growTableColumns.toString()};
const trimLetterSpacingEdges = ${trimLetterSpacingEdges.toString()};
const roundTextWidths = ${roundTextWidths.toString()};
const serveItemsInOrder = ${serveItemsInOrder.toString()};
const raisePaintedTopLayers = ${raisePaintedTopLayers.toString()};
const magnifyLensRows = ${magnifyLensRows.toString()};
const clearInteractiveFrames = ${clearInteractiveFrames.toString()};
const frameInteractiveAreas = ${frameInteractiveAreas.toString()};
const clearGlyphRounding = ${clearGlyphRounding.toString()};
const roundGlyphAdvances = ${roundGlyphAdvances.toString()};
const clearDecorationLayers = ${clearDecorationLayers.toString()};
const decorationRectangle = ${decorationRectangle.toString()};
const decorationBlocked = ${decorationBlocked.toString()};
const paintOnDecorationAreas = ${paintOnDecorationAreas.toString()};
window.__duiSettleStyleAnimations = () => (${settleStyleAnimations.toString()})(true);`;

export type RenderColorScheme = "light" | "dark";

export function explicitRenderColorScheme(value: unknown): RenderColorScheme | undefined {
  return value === "light" || value === "dark" ? value : undefined;
}

export function provenRenderColorScheme(model: Json): RenderColorScheme | undefined {
  return explicitRenderColorScheme(model.documentStyle?.colorScheme);
}

/**
 * The renderer input contract: an explicit caller choice wins, then the document scheme proven
 * by expansion, then the same visible light fallback the in-page renderer records as unproven.
 */
export function resolvedRenderColorScheme(model: Json, input?: Json): RenderColorScheme {
  return explicitRenderColorScheme(input?.colorScheme) ?? provenRenderColorScheme(model) ?? "light";
}

function jsonScript(value: unknown): string {
  return JSON.stringify(value).replaceAll("<", "\\u003c");
}

export function pageHtml(
  model: Json,
  input: Json,
  browserJs: string,
  debugUnresolved: boolean,
): string {
  // Real-screen path: unresolved declarations stay unpainted and carry small out-of-flow
  // labels. Large overlay banners only render with --debug-unresolved.
  const unresolvedCss = debugUnresolved
    ? '.dui-unresolved{outline:2px dashed #d97706;}\n.dui-unresolved::after{content:"unresolved " attr(data-dui-unresolved);position:absolute;left:0;top:0;background:#fff7ed;color:#9a3412;font:10px sans-serif;z-index:2147483647;pointer-events:none;}'
    : "";
  return `<!doctype html><html><head><meta charset="utf-8"><style>
:root,:root>body,#dui-target{margin:0;padding:0;width:100%;height:100%;}
.dui-overlay>*{grid-area:1/1;}
${unresolvedCss}
</style></head><body><div id="dui-target"></div>
<script type="application/json" id="dui-model">${jsonScript(model)}</script>
<script type="application/json" id="dui-input">${jsonScript(input)}</script>
<script>${elementScrollScript}</script>
<script>${browserJs}</script>
</body></html>`;
}

/**
 * Page expression that finishes app-declared CSS transitions and finite CSS animations before
 * a capture (see `settleStyleAnimations` in style-animations.ts). Resolves to its report.
 */
export const SETTLE_STYLE_ANIMATIONS =
  "window.__duiSettleStyleAnimations ? window.__duiSettleStyleAnimations() : Promise.resolve({})";
