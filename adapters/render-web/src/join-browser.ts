// The DOM renderer runs in the page as one classic script, dist/browser.js. Its source is
// split by family into the modules of src/browser/, which import from each other what they
// use. This step joins their compiled parts in the order below, the order the declarations
// were written in, as one strict script: the imports between the parts go, and so does the
// `export` before each declaration, so they share the script's one scope.
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";

export const BROWSER_PARTS = [
  // What makes an executed screen unverified.
  "unverified-executions",
  // Shared types, the renderer's own CSS, inherited properties and the CSS of values.
  "values",
  // Model expressions and the conditions of styles.
  "expressions",
  // Resolving and computing the style values of an element.
  "style-values",
  // Unproven fonts, uncertain sizes and positions, and the labels of unresolved values.
  "diagnostics",
  // Sizes, flex bases and grid lines and tracks.
  "sizes-grid",
  // Fill and mask layers, filters, border images, reflections and offset paths.
  "fills",
  // Transforms and clip shapes.
  "transforms-clips",
  // The paint, strokes and trims of vector drawings.
  "vector-paint",
  // Clip, wrap, crop and box shapes.
  "shapes",
  // Lengths resolved on the element itself.
  "element-lengths",
  // Replaced elements: their natural and proven sizes and the fit of their content.
  "replaced",
  // Multi-column layout.
  "multicol",
  // List markers.
  "list-markers",
  // The rectangle a box paints itself on.
  "decoration-area-spec",
  // The quarter turns and mirrors of images.
  "image-turn",
  // Applying a resolved style to an element, with the passes it needs.
  "apply-style",
  // Placeholders, namespaces, unresolved props and inline styles.
  "elements",
  // Props, images, canvases and controls.
  "props",
  // Motion.
  "motion",
  // The document: its background, fonts, color scheme and root font size.
  "document",
  // Rendering a model into the page.
  "render",
];

// This script runs from dist/, beside the compiled parts.
const dist = import.meta.dirname;
const IMPORT_FROM_PART = /^import \{[^}]*\} from "\.\/[\w-]+\.js";\n/gm;
const parts = BROWSER_PARTS.map((part) =>
  readFileSync(resolve(dist, "browser", `${part}.js`), "utf8")
    .replace(IMPORT_FROM_PART, "")
    .replace(/^export /gm, ""),
);
const script = `"use strict";\n${parts.join("")}`;
// A classic script has no imports or exports: a part may import only from another part.
const left = script.match(/^(import|export)\b.*$/m);
if (left) throw new Error(`dist/browser.js keeps a module statement: ${left[0]}`);
writeFileSync(resolve(dist, "browser.js"), script);
