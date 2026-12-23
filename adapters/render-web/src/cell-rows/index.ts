// The tables of the newer style properties: one row per property with a CSS counterpart,
// read by `src/generate.ts` (value, contrast, scene, mapping) and by the reference of
// `src/fixturelib.ts` (CSS). The rows are built on first use, so that the tables may use
// the scene helpers of `fixturelib.ts`, which imports this module.
import type { CellRow } from "./kit.js";
import { anchorRows } from "./anchor.js";
import { boxRows } from "./boxes.js";
import { depthRows } from "./depth.js";
import { layoutRows } from "./layout.js";
import { lineRows } from "./lines.js";
import { motionRows } from "./motion.js";
import { scrollRows } from "./scroll.js";
import { strokeRows } from "./strokes.js";
import { strutRows } from "./strut.js";
import { edgeRows } from "./edges.js";
import { textWidthRows } from "./text-widths.js";
import { shrinkRows } from "./shrink.js";
import { decorationRows } from "./decoration.js";
import { topLayerRows } from "./top-layer.js";
import { lensRows } from "./lens.js";
import { effectRows } from "./effects.js";
import { frameRows } from "./frames.js";
import { listImageRows } from "./list-images.js";
import { textRows } from "./text.js";
import { typesettingRows } from "./typesetting.js";
import { vectorRows } from "./vector.js";

let rows: Map<string, CellRow> | undefined;

function build(): Map<string, CellRow> {
  const out = new Map<string, CellRow>();
  for (const table of [
    textRows(),
    vectorRows(),
    effectRows(),
    boxRows(),
    layoutRows(),
    depthRows(),
    motionRows(),
    scrollRows(),
    anchorRows(),
    typesettingRows(),
    lineRows(),
    strutRows(),
    strokeRows(),
    edgeRows(),
    textWidthRows(),
    shrinkRows(),
    decorationRows(),
    topLayerRows(),
    lensRows(),
    frameRows(),
    listImageRows(),
  ]) {
    for (const [property, entry] of Object.entries(table)) {
      if (out.has(property)) throw new Error(`two cell rows for ${property}`);
      out.set(property, entry);
    }
  }
  return out;
}

/** The row of a property, if it has one. */
export function cellRow(property: string): CellRow | undefined {
  rows ??= build();
  return rows.get(property);
}

export type { CellRow } from "./kit.js";
