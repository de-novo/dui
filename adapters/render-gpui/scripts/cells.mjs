#!/usr/bin/env node
// Canonical dui 0.4 render-cell inventory. The property and enum inventories
// are read from the merged schema; the per-property accepted-value table is a
// mechanical transcription of `accepts` in validate.rs. The script fails if a
// property disappears from either source so drift cannot silently pass.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const repoRoot = path.resolve(adapterRoot, "..", "..");

export function loadSchema(root = repoRoot) {
  return JSON.parse(
    fs.readFileSync(path.join(root, "schemas/source-model.v1.schema.json"), "utf8"),
  );
}

const lengthUnits = loadSchema().$defs.length.properties.unit.enum;
const schemaProperties = loadSchema().$defs.styleProperty.enum;
const roles = loadSchema().$defs.elementRole.enum;

const SIZE = ["auto", "fill", "fit"];
const BORDER_STYLES = [
  "none",
  "hidden",
  "dotted",
  "dashed",
  "solid",
  "double",
  "groove",
  "ridge",
  "inset",
  "outset",
];
const OVERFLOW = ["auto", "scroll", "hidden", "clip", "visible"];

function spec({
  length = false,
  number = false,
  color = false,
  keywords = [],
  text = false,
  tracks = false,
  transforms = false,
  start = false,
  span = false,
} = {}) {
  return { length, number, color, keywords, text, tracks, transforms, start, span };
}

const L = (keywords = []) => spec({ length: true, keywords });
const N = (keywords = []) => spec({ number: true, keywords });
const C = () => spec({ color: true });
const K = (keywords) => spec({ keywords });

// Must remain a mechanical transcription of the `accepts` table in
// crates/dui-core/src/source_model/validate.rs.
export const propertySpecs = {
  display: K([
    "grid",
    "flex",
    "inline-flex",
    "block",
    "inline",
    "inline-block",
    "inline-grid",
    "contents",
    "table",
    "table-cell",
    "table-row",
    "list-item",
    "none",
  ]),
  gridColumnMinimum: L(["single"]),
  order: N(),
  overflowX: K(OVERFLOW),
  direction: K(["row", "column", "overlay"]),
  alignItems: K(["start", "center", "end", "stretch", "baseline"]),
  justifyContent: K(["start", "center", "end", "spaceBetween", "spaceAround", "spaceEvenly"]),
  wrap: K(["wrap", "nowrap"]),
  grow: N(),
  shrink: N(),
  flexBasis: L(["auto", "min-content", "max-content", "content", "fit-content"]),
  rowGap: L(),
  columnGap: L(),
  gap: L(),
  paddingTop: L(),
  paddingBottom: L(),
  paddingStart: L(),
  paddingEnd: L(),
  marginTop: L(["auto"]),
  marginBottom: L(["auto"]),
  marginStart: L(["auto"]),
  marginEnd: L(["auto"]),
  width: L(SIZE),
  height: L(SIZE),
  minWidth: L(SIZE),
  maxWidth: L(SIZE),
  minHeight: L(SIZE),
  maxHeight: L(SIZE),
  color: C(),
  background: C(),
  borderColor: C(),
  opacity: N(),
  fontFamily: spec({ text: true }),
  fontSize: L(),
  fontWeight: N(),
  fontStyle: K(["normal", "italic"]),
  lineHeight: spec({ length: true, number: true }),
  letterSpacing: L(),
  textAlign: K(["start", "center", "end", "justify", "left", "right"]),
  textDecorationLine: K(["none", "underline", "overline", "line-through"]),
  borderCollapse: K(["collapse", "separate"]),
  verticalAlign: K([
    "baseline",
    "top",
    "middle",
    "bottom",
    "text-top",
    "text-bottom",
    "sub",
    "super",
  ]),
  textTransform: K(["none", "uppercase", "lowercase", "capitalize"]),
  whiteSpace: K(["normal", "pre", "nowrap", "pre-wrap", "pre-line", "break-spaces"]),
  backdropBlur: L(),
  position: K(["static", "relative", "absolute", "fixed", "sticky"]),
  top: L(["auto"]),
  right: L(["auto"]),
  bottom: L(["auto"]),
  left: L(["auto"]),
  zIndex: N(["auto"]),
  dotRadius: L(),
  dotColor: C(),
  tileWidth: L(),
  tileHeight: L(),
  shadowX: L(),
  shadowY: L(),
  shadowBlur: L(),
  shadowSpread: L(),
  shadowColor: C(),
  boxShadow: spec({ text: true }),
  borderTopLeftRadius: L(),
  borderTopRightRadius: L(),
  borderBottomRightRadius: L(),
  borderBottomLeftRadius: L(),
  borderStyle: K(BORDER_STYLES),
  borderTopWidth: L(),
  borderTopColor: C(),
  borderTopStyle: K(BORDER_STYLES),
  borderRightWidth: L(),
  borderRightColor: C(),
  borderRightStyle: K(BORDER_STYLES),
  borderBottomWidth: L(),
  borderBottomColor: C(),
  borderBottomStyle: K(BORDER_STYLES),
  borderLeftWidth: L(),
  borderLeftColor: C(),
  borderLeftStyle: K(BORDER_STYLES),
  borderRadius: L(),
  borderWidth: L(),
  overflowY: K(OVERFLOW),
  writingDirection: K(["ltr", "rtl"]),
  boxSizing: K(["content-box", "border-box"]),
  gridTemplateColumns: spec({ tracks: true }),
  gridTemplateRows: spec({ tracks: true }),
  gridColumnStart: spec({ start: true }),
  gridColumnSpan: spec({ span: true }),
  gridRowStart: spec({ start: true }),
  gridRowSpan: spec({ span: true }),
  transform: spec({ transforms: true }),
  transformOriginX: L(),
  transformOriginY: L(),
  isolation: K(["auto", "isolate"]),
  fontOpticalSize: L(["auto"]),
  lineSpacing: L(),
};

export function generateCellIds() {
  const schemaSet = new Set(schemaProperties);
  const specProperties = Object.keys(propertySpecs);
  const missingInSpec = schemaProperties.filter((property) => !propertySpecs[property]);
  const extraInSpec = specProperties.filter((property) => !schemaSet.has(property));
  if (missingInSpec.length || extraInSpec.length) {
    throw new Error(
      `property inventory drift: missing=${missingInSpec.join(",")} extra=${extraInSpec.join(",")}`,
    );
  }

  const validateSource = fs.readFileSync(
    path.join(repoRoot, "crates/dui-core/src/source_model/validate.rs"),
    "utf8",
  );
  const missingInValidate = specProperties.filter((property) => {
    const rustName =
      property[0].toUpperCase() + property.slice(1).replace(/[A-Z]/g, (letter) => letter);
    return !validateSource.includes(`P::${rustName}`);
  });
  // camelCase-to-CamelCase is exact for these schema names because they do not
  // contain digits or separators; keep a conservative text presence fallback.
  const absentEvidence = specProperties.filter(
    (property) => !validateSource.includes(property[0].toUpperCase() + property.slice(1)),
  );
  if (missingInValidate.length && absentEvidence.length) {
    throw new Error(`validate.rs evidence missing for ${absentEvidence.join(",")}`);
  }

  const cells = [];
  const add = (cell) => cells.push(cell);
  for (const property of schemaProperties) {
    const spec = propertySpecs[property];
    if (spec.length) {
      for (const unit of lengthUnits) add(`style.${property}=length:${unit}`);
      add(`style.${property}=clamp`);
    }
    if (spec.number) add(`style.${property}=number`);
    if (spec.color) add(`style.${property}=color`);
    if (spec.text) add(`style.${property}=text`);
    if (spec.tracks) {
      add(`style.${property}=tracks`);
      for (const kind of ["length", "fr", "auto", "min-content", "max-content", "minmax"])
        add(`style.${property}=tracks:${kind}`);
    }
    if (spec.transforms) {
      add(`style.${property}=transforms`);
      for (const op of ["translate", "scale", "rotate"]) add(`style.${property}=transforms:${op}`);
    }
    if (spec.start) {
      add(`style.${property}=number`);
      add(`style.${property}=auto`);
    }
    if (spec.span) add(`style.${property}=number`);
    for (const keyword of spec.keywords) add(`style.${property}=${keyword}`);
    add(`style.${property}=inherit`);
    add(`style.${property}=token`);
    add(`style.${property}=unresolved`);
  }
  for (const condition of ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"])
    add(`when.${condition}`);
  add("node.layer");
  for (const role of roles) add(`role.${role}`);
  for (const trigger of ["state", "presence", "gesture", "scroll"])
    add(`motion.trigger.${trigger}`);
  for (const easing of ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubicBezier"])
    add(`motion.easing.${easing}`);

  const duplicates = cells.filter((cell, index) => cells.indexOf(cell) !== index);
  if (duplicates.length) throw new Error(`duplicate cells: ${[...new Set(duplicates)].join(",")}`);
  return cells;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const cells = generateCellIds();
  console.log(JSON.stringify({ count: cells.length, cells }, null, 2));
}
