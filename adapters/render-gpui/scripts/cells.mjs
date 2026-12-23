#!/usr/bin/env node
// Canonical dui 0.4 render-cell inventory. Properties, length units and roles
// come from the merged schema; accepted scalar value kinds are probed through
// the canonical dui-core validator compiled into this adapter's validator bin.

import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const repoRoot = path.resolve(adapterRoot, "..", "..");
const validatorBinary =
  process.env.GPUI_VALIDATOR ?? path.join(adapterRoot, "target/debug/validate-fixture");
// Prints the words of the model's keyword values; it links the model without GPUI.
const modelValidator = path.join(repoRoot, "adapters/render-web/model-validator");

export function loadSchema(root = repoRoot) {
  return JSON.parse(
    fs.readFileSync(path.join(root, "schemas/source-model.v1.schema.json"), "utf8"),
  );
}

const schema = loadSchema();
const lengthUnits = schema.$defs.length.properties.unit.enum;
const schemaProperties = schema.$defs.styleProperty.enum;
const roles = schema.$defs.elementRole.enum;

let validatorBuilt = false;

function buildValidator() {
  if (validatorBuilt || process.env.GPUI_VALIDATOR) return;
  execFileSync("cargo", ["build", "--locked", "--bin", "validate-fixture"], {
    cwd: adapterRoot,
    encoding: "utf8",
    maxBuffer: 16 * 1024 * 1024,
    stdio: ["ignore", "pipe", "pipe"],
  });
  validatorBuilt = true;
}

function probe(cases) {
  buildValidator();
  if (!fs.existsSync(validatorBinary)) {
    throw new Error(`canonical validator missing after build: ${validatorBinary}`);
  }
  const stdout = execFileSync(validatorBinary, ["probe"], {
    input: JSON.stringify(cases),
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const parsed = JSON.parse(stdout);
  if (!parsed.ok) throw new Error("canonical validator probe failed");
  return cases.map((_, index) => parsed.results[index]?.valid === true);
}

/** Every word the keyword values of the model's properties are made of, each once. */
function keywordCandidates() {
  const stdout = execFileSync(
    "cargo",
    ["run", "--quiet", "--locked", "--target-dir", "target", "--", "keywords"],
    {
      cwd: modelValidator,
      input: JSON.stringify(schemaProperties),
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    },
  );
  return [...new Set(JSON.parse(stdout).keywords.flat())];
}

function acceptance() {
  const cases = [];
  const keys = [];
  const push = (property, probeName, value, extra = {}) => {
    keys.push({ property, probe: probeName, ...extra });
    cases.push({ property, value });
  };
  const keywords = keywordCandidates();
  for (const property of schemaProperties) {
    for (const unit of lengthUnits) {
      push(property, "length", { kind: "length", value: 10, unit }, { unit });
    }
    push(property, "clamp", {
      kind: "clamp",
      min: { value: 1, unit: "px" },
      preferred: { value: 2, unit: "px" },
      max: { value: 3, unit: "px" },
    });
    push(property, "number", { kind: "number", value: 2 });
    // Unit-interval properties such as fill opacity reject the integer probe.
    push(property, "number", { kind: "number", value: 0.5 });
    push(property, "color", { kind: "color", value: "#112233" });
    push(property, "tracks", { kind: "tracks", tracks: [{ fr: 1 }] });
    push(property, "transforms", {
      kind: "transforms",
      operations: [{ rotate: { degrees: 10 } }],
    });
    push(property, "fillLayers", {
      kind: "fillLayers",
      layers: [{ paint: { kind: "solid", color: "#112233" } }],
    });
    push(property, "textShadows", {
      kind: "textShadows",
      layers: [{
        x: { value: 1, unit: "px" },
        y: { value: -2, unit: "px" },
        blur: { value: 3, unit: "px" },
      }],
    });
    push(property, "clipShape", {
      kind: "clipShape",
      clips: [{ shape: { box: "borderBox" } }],
    });
    push(property, "position", {
      kind: "position",
      x: { alignment: 0.5 },
      y: { alignment: 0.5 },
    });
    push(property, "scrollbarColor", {
      kind: "scrollbarColor",
      thumb: "#112233",
      track: "#445566",
    });
    push(property, "dashPattern", {
      kind: "dashPattern",
      dashes: [{ value: 1, unit: "px" }, { value: 2, unit: "px" }],
    });
    push(property, "text", { kind: "keyword", value: "zz-open-keyword-probe" });
    push(property, "quotedText", { kind: "keyword", value: '"zz quoted probe"' });
    for (const keyword of keywords) {
      push(property, "keyword", { kind: "keyword", value: keyword }, { keyword });
    }
  }
  const valid = probe(cases);
  const rules = Object.fromEntries(
    schemaProperties.map((property) => [
      property,
      {
        length: false,
        lengthUnits: [],
        number: false,
        color: false,
        keywords: [],
        text: false,
        quotedText: false,
        tracks: false,
        transforms: false,
        fillLayers: false,
        textShadows: false,
        clipShape: false,
        position: false,
        scrollbarColor: false,
        dashPattern: false,
      },
    ]),
  );
  keys.forEach((key, index) => {
    if (!valid[index]) return;
    const spec = rules[key.property];
    if (key.probe === "length") {
      spec.length = true;
      spec.lengthUnits.push(key.unit);
    } else if (key.probe === "keyword") spec.keywords.push(key.keyword);
    else spec[key.probe] = true;
  });
  for (const spec of Object.values(rules)) {
    if (spec.text) spec.keywords = [];
  }
  return rules;
}

export function propertyRules() {
  const specs = acceptance();
  const missing = schemaProperties.filter((property) => !specs[property]);
  const extra = Object.keys(specs).filter((property) => !schemaProperties.includes(property));
  if (missing.length || extra.length) {
    throw new Error(`acceptance probe mismatch: missing=${missing.join(",")} extra=${extra.join(",")}`);
  }
  return Object.fromEntries(schemaProperties.map((property) => [property, specs[property]]));
}

export function generateCellIds() {
  const specs = propertyRules();
  const cells = [];
  const add = (cell) => cells.push(cell);
  for (const property of schemaProperties) {
    const spec = specs[property];
    for (const unit of spec.lengthUnits) add(`style.${property}=length:${unit}`);
    if (spec.clamp) add(`style.${property}=clamp`);
    if (spec.number) add(`style.${property}=number`);
    if (spec.color) add(`style.${property}=color`);
    if (spec.text || spec.quotedText) add(`style.${property}=text`);
    if (spec.tracks) {
      add(`style.${property}=tracks`);
      for (const kind of ["length", "fr", "auto", "min-content", "max-content", "minmax"])
        add(`style.${property}=tracks:${kind}`);
    }
    if (spec.transforms) {
      add(`style.${property}=transforms`);
      for (const op of ["translate", "scale", "rotate"]) add(`style.${property}=transforms:${op}`);
    }
    if (spec.fillLayers) add(`style.${property}=fillLayers`);
    if (spec.textShadows) add(`style.${property}=textShadows`);
    if (spec.clipShape) {
      add(`style.${property}=clipShape`);
      for (const shape of ["box", "circle", "ellipse", "inset", "polygon", "rect", "xywh"])
        add(`style.${property}=clipShape:${shape}`);
    }
    if (spec.position) {
      add(`style.${property}=position`);
      for (const variant of ["edge-offset", "length", "percentage"])
        add(`style.${property}=position:${variant}`);
    }
    if (spec.scrollbarColor) add(`style.${property}=scrollbarColor`);
    if (spec.dashPattern) add(`style.${property}=dashPattern`);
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
