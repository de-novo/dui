// The fixture library: scenes, their models and the independent reference the adapter is
// compared with, split by family in src/fixture/ as the renderer is in src/browser/.
export { baseModel } from "./fixture/model.js";
export { referenceCssFor } from "./fixture/reference-css.js";
export { sceneHtml } from "./fixture/reference-html.js";
export {
  type PreparedScene,
  boxScene,
  flexChildScene,
  flexContainerScene,
  gridScene,
  listScene,
  multicolScene,
  overflowScene,
  positionScene,
  prepareScene,
  sceneArtifacts,
  sceneChildren,
  svgPaintScene,
  tableScene,
  textScene,
} from "./fixture/scenes.js";
export { clipShapeCss } from "./fixture/transforms-clips.js";
export {
  BASELINE_STAGE,
  type CellFont,
  FONT_SCALE,
  LENGTH_EXAMPLES,
  REFERENCE_STAGE,
  type ReferenceCase,
  STAGE_HEIGHT,
  STAGE_WIDTH,
  type SceneDecl,
  type SceneNode,
  TARGET_STAGE,
  VIEWS,
  type View,
  attrEscape,
  borderSpacingCss,
  color,
  decl,
  htmlEscape,
  keyword,
  length,
  lengthCss,
  lengthExpressionCss,
  number,
  scalarCss,
} from "./fixture/values.js";
