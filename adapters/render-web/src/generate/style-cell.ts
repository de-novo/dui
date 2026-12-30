// One style cell: its scene with the tested and contrast values, its views and assertions.
import { cellRow } from "../cell-rows/index.js";
import type { Cell, Json, PropertyAcceptance } from "../cells.js";
import { bareLength } from "../clip-shape-values.js";
import {
  BASELINE_STAGE,
  REFERENCE_STAGE,
  TARGET_STAGE,
  VIEWS,
  decl,
  keyword,
  length,
  prepareScene,
  sceneArtifacts,
  sceneChildren,
  type SceneNode,
} from "../fixturelib.js";
import { differentValue } from "./contrast.js";
import { replacedPixelAssertions, replacedReferenceGeometry } from "./replaced.js";
import {
  GRID_CHILD,
  IMPLICIT_GRID,
  findParentOfTarget,
  findTarget,
  sceneFor,
  structuredInheritance,
} from "./scenes.js";
import { representativeValue, valueForCell } from "./test-values.js";

/**
 * Properties of the shared scenes whose drawing Chrome rasterizes by page position: a blur
 * of the backdrop samples the page around the box at its place, so the reference and the
 * baseline are captured in turn where the target is.
 */
const STAGES_IN_TURN = new Set(["backdropBlur"]);

function tokenFor(value: Json): Json[] {
  return [
    {
      id: "src/Fixture.tsx#cellToken",
      name: "cellToken",
      group: "other",
      value,
    },
  ];
}

export function mappingFor(property: string): string {
  const custom: Record<string, string> = {
    direction:
      "adapter maps row/column/row-reverse/column-reverse to flex direction and overlay to a single-cell grid",
    gridColumnMinimum:
      "adapter expands the neutral auto-fit minimum or single track to grid-template-columns",
    dotRadius: "adapter composes the neutral dot pattern as a radial-gradient tile",
    dotColor: "adapter composes the neutral dot pattern as a radial-gradient tile",
    tileWidth: "adapter composes the neutral dot pattern as a radial-gradient tile",
    tileHeight: "adapter composes the neutral dot pattern as a radial-gradient tile",
    shadowX:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowY:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowBlur:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowSpread:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    shadowColor:
      "adapter composes the five neutral shadow fields into one CSS box-shadow layer when boxShadow is absent",
    writingDirection: "adapter maps the neutral writing direction to the CSS direction property",
    listStyleType:
      "adapter draws the expanded marker content and counter identity as a ::marker; cyclic symbolic identities use the browser's UA-chosen symbolic geometry rather than the source declaration",
    listStylePosition:
      "adapter positions the expanded ::marker inside or outside from marker evidence rather than passing through the source declaration",
    columnCount:
      "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved",
    columnWidth:
      "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved",
    columnFill:
      "adapter manually places proven whole block children in multi-column containers and leaves fragmentation unresolved",
    columnSpan:
      "adapter exposes column spanning on children; span-all fragmentation stays explicitly unresolved",
    breakInside:
      "adapter uses break avoidance as evidence that a multicol child is whole; breakable content stays explicitly unresolved",
    maxLines:
      "adapter draws maxLines with the legacy vertical -webkit-box clamp (CSS Overflow 4 §webkit-line-clamp) and clips block-axis overflow",
    blockEllipsis:
      "adapter draws an ellipsis with the legacy clamp, and a clamp without one with a block size of `maxLines` lines",
    inlineTruncation: "adapter maps the neutral inline truncation mode to CSS text-overflow",
    lineSpacing:
      "adapter implements extra line spacing in addition to lineHeight when CSS has no separate property",
    transform:
      "adapter emits transform operations in reverse CSS order so the model order is the visible operation order",
    clipShape:
      "adapter serializes the neutral clip shape back to the CSS clip-path basic shape it means; a multi-shape intersection is reported unsupported instead of drawn unclipped",
    fillPaint:
      "adapter writes the model fill paint as the CSS fill property; markup presentation attributes never reach the reconstructed element",
    strokePaint:
      "adapter writes the model stroke paint as the CSS stroke property; markup presentation attributes never reach the reconstructed element",
    strokeDashArray:
      "adapter serializes the neutral dash pattern as the space-separated CSS stroke-dasharray list it means",
    replacedContentFit:
      "adapter serializes the neutral replaced-content fit to object-fit only when the natural dimensions needed by the fit are proven; otherwise the fit is unresolved",
    replacedContentPosition:
      "adapter serializes the neutral two-axis replaced-content position to object-position after the fit is proven",
  };
  return (
    custom[property] ??
    cellRow(property)?.mapping ??
    `dui's own picture of ${property} is compared with the CSS of the reference page in Chrome by \`gpui-pictures cells\``
  );
}

function assertions(property: string, cell: Cell, structured: boolean): Json[] {
  const percent =
    cell.value?.kind === "length" && cell.value.unit === "percent"
      ? cellRow(property)?.percentScene
      : undefined;
  const checks: Json[] = [
    {
      type: "regionEqual",
      target: TARGET_STAGE,
      reference: REFERENCE_STAGE,
      tolerance: percent ? 0 : 2,
    },
  ];
  if (
    structured ||
    (property === "textDecorationThickness" &&
      cell.value?.kind === "keyword" &&
      ["auto", "from-font"].includes(cell.value.keyword)) ||
    property === "backgroundClip" ||
    property === "overflowWrap" ||
    property === "scrollbarWidth" ||
    property === "scrollbarColor" ||
    property === "scrollbarGutter" ||
    property === "tableLayout" ||
    property === "borderSpacing" ||
    property === "replacedContentFit" ||
    property === "replacedContentPosition" ||
    IMPLICIT_GRID.has(property) ||
    // A table row is proved only where its value changes what Chrome paints.
    cellRow(property)
  ) {
    checks.push({
      type: "regionsDiffer",
      reference: REFERENCE_STAGE,
      baseline: BASELINE_STAGE,
      ...(structured ? { minDifferentPixels: 256 } : {}),
      ...(percent ? { minDifferentPixels: percent.minDifferentPixels } : {}),
    });
  }
  checks.push(...replacedPixelAssertions(property, cell));
  return checks;
}

/**
 * The scene changes a few cells need: the legacy hidden rectangle and a rounded box of the
 * clip shapes, and the tracks and lines of the grid area cells.
 */
function fitSceneToCell(
  value: NonNullable<Cell["value"]>,
  property: string,
  scene: SceneNode,
  target: SceneNode,
): void {
  if (
    (property === "textDecorationInsetStart" || property === "textDecorationInsetEnd") &&
    value.kind === "keyword" &&
    value.keyword === "auto"
  ) {
    // CSS accepts only the single keyword. The baseline resets the companion
    // edge when the tested keyword drops out, keeping a valid two-length pair.
    const other =
      property === "textDecorationInsetStart"
        ? "textDecorationInsetEnd"
        : "textDecorationInsetStart";
    target.style = [...(target.style ?? []), decl(other, keyword("auto"))];
    target.baselineStyle = [decl(other, length(0))];
  }
  if (property === "clipShape" && value.kind === "clipShape") {
    if (value.shape === "rect") {
      // The legacy visually hidden pattern is an absolutely positioned 1px box.
      target.style = [
        ...(target.style ?? []).filter(
          (entry) => entry.property !== "width" && entry.property !== "height",
        ),
        decl("width", length(1)),
        decl("height", length(1)),
        decl("position", keyword("absolute")),
      ];
    }
    if (value.shape === "box") {
      // A bare geometry box clips with the corner shaping the element's own
      // border radius gives that box, so the scene needs a radius to show it.
      target.style = [...(target.style ?? []), decl("borderRadius", length(10))];
    }
  }
  if (property === "gridTemplateAreas") {
    target.style = [
      ...(target.style ?? []),
      decl("gridTemplateColumns", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(32)] }),
      decl("gridTemplateRows", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(24)] }),
    ];
    const firstChild = target.children?.[0];
    if (firstChild) {
      const rail = { kind: "gridLine", name: "rail" };
      firstChild.style = [
        ...(firstChild.style ?? []),
        decl("gridRowStart", rail),
        decl("gridRowEnd", rail),
        decl("gridColumnStart", rail),
        decl("gridColumnEnd", rail),
      ];
    }
  }
  if (GRID_CHILD.has(property) && value.kind === "gridLine") {
    const grid = scene.children?.[0];
    if (grid) {
      grid.style = [
        ...(grid.style ?? []),
        decl("gridTemplateColumns", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(36)] }),
        decl("gridTemplateRows", { kind: "tracks", tracks: [{ fr: 1 }, bareLength(24)] }),
        decl("gridTemplateAreas", {
          kind: "gridAreas",
          rows: [
            [null, "rail"],
            ["foot", null],
          ],
        }),
      ];
    }
  }
}

/** The views of a cell: its stages, markup and assertions in each view. */
function cellViews(
  property: string,
  cell: Cell,
  prepared: ReturnType<typeof prepareScene>,
  structured: boolean,
) {
  const views = VIEWS.map((view) => {
    const artifacts = sceneArtifacts(prepared, view);
    return {
      width: view.width,
      height: view.height,
      targetStage: TARGET_STAGE,
      referenceStage: REFERENCE_STAGE,
      baselineStage: BASELINE_STAGE,
      input: prepared.input,
      referenceHtml: artifacts.referenceHtml,
      baselineHtml: artifacts.baselineHtml,
      actions: [],
      assertions: assertions(property, cell, structured).filter(
        (assertion) =>
          !(
            property === "borderSpacing" &&
            cell.value?.kind === "inherit" &&
            assertion.type === "regionsDiffer"
          ),
      ),
    };
  });
  // The control must visibly differ, even when both renderers ignore the same property.
  if (property === "wordBreak") {
    for (const view of views) {
      view.assertions.push({
        type: "regionsDiffer",
        reference: REFERENCE_STAGE,
        baseline: BASELINE_STAGE,
      });
    }
  }
  return views;
}

function contrastScene(
  cell: Cell,
  property: string,
  test: Json,
  acceptance: Map<string, PropertyAcceptance>,
): SceneNode {
  if (!cell.value) throw new Error("missing cell value");
  const scene = sceneFor(property, test);
  const target = findTarget(scene);
  if (!target) throw new Error(`no target for ${cell.id}`);
  fitSceneToCell(cell.value, property, scene, target);
  const contrast = differentValue(property, test, acceptance.get(property));
  target.style = [...(target.style ?? []), decl(property, contrast)];
  const copyContrast = (node: SceneNode): void => {
    for (const child of sceneChildren(node)) {
      if (child.cellTarget) child.style = [...(child.style ?? []), decl(property, contrast)];
      copyContrast(child);
    }
  };
  copyContrast(scene);
  if (cell.value.kind === "inherit") {
    const parent = findParentOfTarget(scene);
    if (!parent) throw new Error(`no inherit parent for ${cell.id}`);
    parent.style = [...(parent.style ?? []), decl(property, representativeValue(property))];
  }
  return scene;
}

export function buildStyleCell(
  cell: Cell,
  acceptance: Map<string, PropertyAcceptance>,
): { model: Json; spec: Json } | undefined {
  if (!cell.property || !cell.value || cell.value.kind === "unresolved") return undefined;
  const property = cell.property;
  const test = valueForCell(cell);
  const structured = cell.value.kind === "inherit" ? structuredInheritance(property) : undefined;
  const scene = structured ?? contrastScene(cell, property, test, acceptance);
  const tokens = cell.value.kind === "token" ? tokenFor(representativeValue(property)) : [];
  const input =
    property === "replacedContentFit" || property === "replacedContentPosition"
      ? { assetBaseUrl: "https://fixture.invalid/" }
      : (cellRow(property)?.input ?? {});
  const prepared = prepareScene(scene, decl(property, test), tokens, input);
  const views = cellViews(property, cell, prepared, structured !== undefined);
  const first = sceneArtifacts(prepared, VIEWS[0]);
  // Scroll-indicator effects are invisible in the default capture browser: it hides
  // scrollbars, which also zeroes every classic gutter. These cells capture in a browser
  // launched with classic scrollbars instead, where the modeled values paint and reserve
  // gutter space exactly as the reference CSS does.
  const classicScrollbars =
    property === "scrollbarWidth" ||
    property === "scrollbarColor" ||
    property === "scrollbarGutter" ||
    cellRow(property)?.classicScrollbars === true;
  const stagesInTurn = cellRow(property)?.stagesInTurn === true || STAGES_IN_TURN.has(property);
  const referenceGeometry = replacedReferenceGeometry(property, cell);
  return {
    model: first.model,
    spec: {
      cell: cell.id,
      ...(structured ? { requireResolved: true } : {}),
      input: prepared.input,
      ...(referenceGeometry ? { referenceGeometry } : {}),
      views,
      ...(classicScrollbars || stagesInTurn
        ? {
            capture: {
              ...(classicScrollbars ? { scrollbarType: "classic" } : {}),
              ...(stagesInTurn ? { stagesInTurn } : {}),
            },
          }
        : {}),
    },
  };
}
