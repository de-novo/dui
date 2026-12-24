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

/** The most equal pictures of one host that are drawn again without a cell's value. */
export const MOST_TRIED = 4;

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

const cellOf = (declaration) => {
  const form = cellForm(declaration.value);
  return form === undefined ? undefined : `style.${declaration.property}=${form}`;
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
 * The pictures to draw again for each wanted cell: those of the case that declares the value
 * itself first, then by name, at most MOST_TRIED. `pictures` are { name, own, uses }.
 */
export function triedPictures(pictures, wanted) {
  const tried = new Map();
  const sorted = [...pictures].sort((a, b) => a.name.localeCompare(b.name));
  for (const cell of wanted) {
    const using = sorted.filter((picture) => picture.uses.has(cell));
    const first = [...using.filter((picture) => picture.own.has(cell)), ...using.filter((picture) => !picture.own.has(cell))];
    if (first.length) tried.set(cell, first.slice(0, MOST_TRIED));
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

/** What the hosts say of one cell, in host order: `{ host, finding }`. */
export function cellFindings(proofs, cell) {
  return Object.keys(proofs.hosts)
    .sort()
    .map((host) => ({ host, finding: proofs.cells[`${host} ${cell}`] }))
    .filter((one) => one.finding);
}
