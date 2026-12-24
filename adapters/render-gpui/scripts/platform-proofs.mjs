// The committed proofs of the platform hosts (compare-platform-pictures.mjs --proofs) for the
// render cells whose value Chrome cannot draw. A host picture proves a cell only when the
// picture is equal to the host's own, its model declares the cell's value, and drawing the
// same model without that declaration changes dui's picture: a value that has no visible
// effect in a picture proves nothing there.
//
// The file is kept small and stable: each host with its version and options, then one line
// per host and cell, sorted, with no times and no pixel counts.

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
export const proofsPath = path.join(adapterRoot, "fixtures/platform-verdicts.json");

/** The most equal pictures of one host, each of another case, drawn again without a value. */
export const MOST_TRIED = 8;

/** The name a cell gives a model value, as adapters/render-web/src/cells.ts names it. */
export function cellForm(value) {
  switch (value?.kind) {
    case "length":
      return `length:${value.unit}`;
    case "keyword":
      return value.value;
    case "clamp":
    case "number":
    case "color":
    case "token":
    case "fillLayers":
    case "transforms":
    case "filters":
      return value.kind;
    default:
      return undefined;
  }
}

let known;
/** Whether the render cells name this cell. */
function isCell(cell) {
  known ??= new Set(JSON.parse(fs.readFileSync(path.resolve(adapterRoot, "../../rules/render/web.json"), "utf8")).cells.map((row) => row.cell));
  return known.has(cell);
}

const cellOf = ({ property, value }) => {
  let form = cellForm(value);
  // A property that takes any text has one cell for all of it.
  if (value?.kind === "keyword" && !isCell(`style.${property}=${form}`) && isCell(`style.${property}=text`)) form = "text";
  return form === undefined ? undefined : `style.${property}=${form}`;
};

/** The style cells whose values a model tree declares. */
export function cellUses(root, found = new Set()) {
  for (const declaration of root.style ?? []) {
    const cell = cellOf(declaration);
    if (cell) found.add(cell);
  }
  for (const child of root.children ?? []) cellUses(child, found);
  return found;
}

/** A copy of a model tree without the declarations of one cell. */
export function withoutCell(root, cell) {
  const copy = { ...root };
  if (root.style) copy.style = root.style.filter((declaration) => cellOf(declaration) !== cell);
  if (root.children) copy.children = root.children.map((child) => withoutCell(child, cell));
  return copy;
}

/**
 * The pictures to draw again for each wanted cell, at most MOST_TRIED: the cases in turn, so
 * that every case is tried before a second scene of any, the cases that declare the value
 * themselves first, then by name. A value can show in one scene of a case and not in another
 * (a hover band on a light surface only), so a case's other scenes come after. `pictures`
 * are { name, case, own, uses }.
 */
export function triedPictures(pictures, wanted) {
  const tried = new Map();
  const sorted = [...pictures].sort((a, b) => a.name.localeCompare(b.name));
  for (const cell of wanted) {
    const using = sorted.filter((picture) => picture.uses.has(cell));
    const first = [...using.filter((picture) => picture.own.has(cell)), ...using.filter((picture) => !picture.own.has(cell))];
    const byCase = new Map();
    for (const picture of first) {
      const name = picture.case ?? picture.name;
      byCase.set(name, [...(byCase.get(name) ?? []), picture]);
    }
    const turns = [];
    for (let round = 0; turns.length < Math.min(MOST_TRIED, first.length); round += 1)
      for (const scenes of byCase.values()) if (scenes[round]) turns.push(scenes[round]);
    if (turns.length) tried.set(cell, turns.slice(0, MOST_TRIED));
  }
  return tried;
}

/**
 * What one host says of each wanted cell its pictures use: `shown` names an equal picture the
 * value changes, `unseen` an equal picture it does not change, `unequal` a picture that uses
 * it where dui's picture is not equal to the host's.
 */
export function hostFindings({ wanted, equal, unequal, shown }) {
  const findings = {};
  for (const cell of wanted) {
    const proof = shown.get(cell);
    if (proof?.shown) findings[cell] = `shown in ${proof.shown}`;
    else if (proof?.unseen) findings[cell] = `no visible effect in ${proof.unseen}`;
    else {
      const other = unequal.filter((picture) => picture.uses.has(cell)).map((picture) => picture.name).sort()[0];
      if (other && !equal.some((picture) => picture.uses.has(cell))) findings[cell] = `used only where the pictures are not equal: ${other}`;
    }
  }
  return findings;
}

export function readProofs(file = proofsPath) {
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, "utf8")) : { hosts: {}, cells: {} };
}

/** Replaces what one host says, and writes the file with one host and cell a line. */
export function writeHostProofs(host, entry, findings, file = proofsPath) {
  const proofs = readProofs(file);
  proofs.hosts[host] = entry;
  for (const key of Object.keys(proofs.cells)) if (key.startsWith(`${host} `)) delete proofs.cells[key];
  for (const [cell, finding] of Object.entries(findings)) proofs.cells[`${host} ${cell}`] = finding;
  const hosts = Object.keys(proofs.hosts).sort();
  const keys = Object.keys(proofs.cells).sort();
  const line = (key, value, last) => `  ${JSON.stringify(key)}: ${JSON.stringify(value)}${last ? "" : ","}`;
  const text = [
    "{",
    '"hosts": {',
    ...hosts.map((name, at) => line(name, proofs.hosts[name], at === hosts.length - 1)),
    "},",
    '"cells": {',
    ...keys.map((key, at) => line(key, proofs.cells[key], at === keys.length - 1)),
    "}",
    "}",
  ];
  fs.writeFileSync(file, `${text.join("\n")}\n`);
}

/** Whether a finding proves its cell: an equal picture it shows in, or the same picture. */
export const isProof = (finding) => finding.startsWith("shown in ") || finding.startsWith("same picture as the proven ");

/** What the hosts say of one cell, in host order: `{ host, finding }`. */
export function cellFindings(proofs, cell) {
  return Object.keys(proofs.hosts)
    .sort()
    .map((host) => ({ host, finding: proofs.cells[`${host} ${cell}`] }))
    .filter((one) => one.finding);
}

const VIEWPORT = {
  width: ["vw", "svw", "lvw", "dvw", "cqw", "cqi"],
  height: ["vh", "svh", "lvh", "dvh", "cqh", "cqb"],
  min: ["vmin", "cqmin"],
  max: ["vmax", "cqmax"],
};

/** The words a finding gives a value: `2 px`, `middle`. */
export function valueWords(value) {
  if (value?.kind === "length") return `${value.value} ${value.unit}`;
  return value?.kind === "keyword" ? value.value : String(value?.kind);
}

/**
 * The same length as `value` in `form`, where its meaning there is known without font
 * metrics: `undefined` otherwise. `context` holds the element's font size, the root's and
 * the screen the picture is drawn in.
 */
export function sameLength(value, form, { fontSize, rootFontSize, screen }) {
  if (value?.kind !== "length" || !["px", "dp"].includes(value.unit)) return undefined;
  const pixels = value.value;
  const length = (amount, unit) => ({ kind: "length", value: amount, unit });
  if (form === "clamp") {
    const bound = { value: pixels, unit: "px" };
    return { kind: "clamp", min: bound, preferred: bound, max: bound };
  }
  const unit = form.startsWith("length:") ? form.slice("length:".length) : undefined;
  if (!unit) return undefined;
  if (["px", "dp", "sp"].includes(unit)) return length(pixels, unit);
  if (unit === "pt") return length(pixels * 0.75, unit);
  if (unit === "rem" && rootFontSize) return length(pixels / rootFontSize, unit);
  if (unit === "em" && fontSize) return length(pixels / fontSize, unit);
  const side = Object.entries(VIEWPORT).find(([, units]) => units.includes(unit))?.[0];
  if (!side) return undefined;
  const extent = { width: screen.width, height: screen.height, min: Math.min(screen.width, screen.height), max: Math.max(screen.width, screen.height) }[side];
  return length((pixels / extent) * 100, unit);
}

/** The font size of an element, from its parent's and its own declaration. */
function fontSizeOf(node, inherited, rootFontSize) {
  const value = node.style?.findLast((declaration) => declaration.property === "fontSize")?.value;
  if (value?.kind !== "length") return inherited;
  if (["px", "dp", "sp"].includes(value.unit)) return value.value;
  if (value.unit === "em" && inherited) return value.value * inherited;
  if (value.unit === "percent" && inherited) return (value.value / 100) * inherited;
  if (value.unit === "rem" && rootFontSize) return value.value * rootFontSize;
  return undefined;
}

const PROOF_TOKEN = "host#sameValue";

/**
 * A copy of an expanded model whose declarations of the proven cell are written in `form`
 * with the same meaning, or `undefined` when one of them has no such writing. `inherit`
 * moves the value to the parent; `token` names a token that resolves to it.
 */
export function rewrittenModel(model, proven, form, screen) {
  const rootFontSize = model.documentStyle?.rootFontSize?.value;
  let failed = false;
  let found = 0;
  let original;
  const rewrite = (node, parent, inherited) => {
    const fontSize = fontSizeOf(node, inherited, rootFontSize);
    const copy = { ...node };
    if (node.style) {
      copy.style = node.style.map((declaration) => {
        if (cellOf(declaration) !== proven) return declaration;
        found += 1;
        original ??= declaration.value;
        if (form === "inherit") {
          if (!parent) failed = true;
          else parent.style = [...(parent.style ?? []), { ...declaration }];
          return { ...declaration, value: { kind: "keyword", value: "inherit" } };
        }
        if (form === "token") return { ...declaration, value: { kind: "token", token: PROOF_TOKEN, resolved: declaration.value } };
        const value = sameLength(declaration.value, form, { fontSize, rootFontSize, screen });
        if (!value) failed = true;
        return { ...declaration, value };
      });
    }
    if (node.children) copy.children = node.children.map((child) => rewrite(child, copy, fontSize));
    return copy;
  };
  const components = model.components.map((component) => ({ ...component, root: rewrite(component.root, undefined, rootFontSize) }));
  if (failed || !found) return undefined;
  const copy = { ...model, components };
  if (form === "token") {
    const location = components[0].location;
    copy.tokens = [...(model.tokens ?? []), { id: PROOF_TOKEN, name: "sameValue", group: "other", value: original, syntax: "theme", location }];
  }
  return { model: copy, original };
}

/**
 * The other forms of each proven cell's property to draw again: the wanted cells of that
 * property in another unit, as clamp, as a token or inherited.
 */
export function sameValueTries(proven, wanted) {
  const tries = [];
  for (const [cell, picture] of proven) {
    const [property, form] = [cell.slice(0, cell.indexOf("=")), cell.slice(cell.indexOf("=") + 1)];
    for (const other of wanted) {
      if (proven.has(other) || !other.startsWith(`${property}=`)) continue;
      const otherForm = other.slice(property.length + 1);
      const lengths = form.startsWith("length:") && (otherForm.startsWith("length:") || otherForm === "clamp");
      if (lengths || otherForm === "token" || otherForm === "inherit") tries.push({ cell: other, form: otherForm, proven: cell, picture });
    }
  }
  return tries;
}
